//! MOTH's side of a running addon: its process, and the conversation with it.

use std::{
    io::{self, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use super::protocol::{Block, FromAddon, ToAddon, parse_blocks, receive, send};

/// Started with this, MOTH runs an addon instead of opening its window.
pub const HOST_ARGUMENT: &str = "--addon-host";
/// The addon's process gives up by itself after 5 seconds. This is for when it cannot.
const TIME_LIMIT: Duration = Duration::from_secs(8);
/// Between two answers. Stops a script from keeping MOTH busy.
const MAX_CALLS: u32 = 1000;

/// A started addon process, or a stand-in for one in tests.
pub struct Connection {
    pub input: Box<dyn Write + Send>,
    pub output: Box<dyn Read + Send>,
    pub kill: Box<dyn Fn() + Send + Sync>,
}

pub type Connect = Arc<dyn Fn() -> io::Result<Connection> + Send + Sync>;

/// What a running addon can cause. Everything here has been checked for form, and
/// `call` checks permissions.
pub trait Listener: Send + 'static {
    fn view(&self, tab: &str, content: Result<Vec<Block>, String>);
    /// `by_user` says whether the user has just pressed something in the addon.
    fn call(&self, request: Value, by_user: bool) -> Result<Value, String>;
    /// A mistake the addon can go on after.
    fn error(&self, text: &str);
    fn log(&self, text: &str);
    fn failed(&self, reason: &str);
}

enum Incoming {
    Request(ToAddon),
    Tick {
        timer: u32,
        /// Cleared when the addon gets it.
        waiting: Arc<AtomicBool>,
    },
    /// The process has ended or should.
    End,
}

/// Where requests for an addon go, in order.
#[derive(Clone)]
pub struct Inbox(Sender<Incoming>);

/// The other end of an `Inbox`.
pub struct Requests(Receiver<Incoming>);

pub fn inbox() -> (Inbox, Requests) {
    let (sender, receiver) = mpsc::channel();
    (Inbox(sender), Requests(receiver))
}

// Sending fails only if the addon has just ended, which is reported separately.
impl Inbox {
    pub fn send(&self, request: ToAddon) {
        let _ = self.0.send(Incoming::Request(request));
    }

    pub fn tick(&self, timer: u32, waiting: Arc<AtomicBool>) {
        let _ = self.0.send(Incoming::Tick { timer, waiting });
    }

    fn end(&self) {
        let _ = self.0.send(Incoming::End);
    }
}

impl Requests {
    fn next(&self) -> Option<ToAddon> {
        match self.0.recv().ok()? {
            Incoming::Request(request) => Some(request),
            Incoming::Tick { timer, waiting } => {
                waiting.store(false, Ordering::SeqCst);
                Some(ToAddon::Timer { id: timer })
            }
            Incoming::End => None,
        }
    }
}

pub struct Instance {
    inbox: Inbox,
    stop: Arc<Stop>,
}

#[derive(Default)]
struct Stop {
    stopped: AtomicBool,
    kill: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>,
}

impl Stop {
    fn now(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(kill) = self.kill.get() {
            kill();
        }
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

impl Instance {
    /// Returns at once. Requests wait until the addon has started.
    pub fn start(
        connect: Connect,
        start: ToAddon,
        (inbox, requests): (Inbox, Requests),
        listener: impl Listener,
    ) -> Self {
        let stop = Arc::new(Stop::default());
        let instance = Self {
            inbox: inbox.clone(),
            stop: stop.clone(),
        };
        thread::spawn(move || {
            let result = converse(&connect, start, (inbox, &requests), &listener, &stop);
            let stopped = stop.is_stopped();
            stop.now();
            if let Err(reason) = result
                && !stopped
            {
                listener.failed(&reason);
            }
        });
        instance
    }

    pub fn send(&self, request: ToAddon) {
        self.inbox.send(request);
    }

    /// Ends the process, whatever it is doing.
    pub fn stop(&self) {
        self.stop.now();
        self.inbox.end();
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.stop();
    }
}

fn converse(
    connect: &Connect,
    start: ToAddon,
    (inbox, requests): (Inbox, &Requests),
    listener: &impl Listener,
    stop: &Stop,
) -> Result<(), String> {
    let Connection {
        mut input,
        output,
        kill,
    } = connect().map_err(|e| format!("its process could not start: {e}"))?;
    let _ = stop.kill.set(kill);
    if stop.is_stopped() {
        // Stopped before there was anything to kill.
        stop.now();
        return Ok(());
    }

    let (sender, messages) = mpsc::sync_channel(16);
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        loop {
            let message = receive::<FromAddon>(&mut output).transpose();
            let last = !matches!(message, Some(Ok(_)));
            if message.is_some_and(|message| sender.send(message).is_err()) || last {
                break;
            }
        }
        // It may have ended while nothing was being asked of it.
        drop(sender);
        inbox.end();
    });

    let mut next = Some(start);
    while let Some(request) = next {
        let gone = |_| "it stopped unexpectedly".to_owned();
        send(&mut input, &request).map_err(gone)?;
        let mut deadline = Instant::now() + TIME_LIMIT;
        let mut calls = 0;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let message = match messages.recv_timeout(left) {
                Ok(Ok(message)) => message,
                Ok(Err(error)) => return Err(format!("it sent something unusable: {error}")),
                Err(RecvTimeoutError::Timeout) => return Err("it stopped responding".into()),
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("it stopped unexpectedly".into());
                }
            };
            // Nothing a stopped addon still wanted may happen.
            if stop.is_stopped() {
                return Ok(());
            }
            calls += 1;
            if calls > MAX_CALLS {
                return Err(format!("it made more than {MAX_CALLS} requests at once"));
            }
            match message {
                FromAddon::Log { text } => listener.log(&text),
                FromAddon::Call { request: call } => {
                    let asked = Instant::now();
                    let (value, error) = match listener.call(call, request.is_from_user()) {
                        Ok(value) => (value, None),
                        Err(error) => (Value::Null, Some(error)),
                    };
                    // MOTH's own work is not the addon's fault.
                    deadline += asked.elapsed();
                    send(&mut input, &ToAddon::Reply { value, error }).map_err(gone)?;
                }
                FromAddon::Failed { reason } => return Err(reason),
                FromAddon::Done { views, error } => {
                    for view in views {
                        let content = view.error.map_or_else(|| parse_blocks(view.blocks), Err);
                        listener.view(&view.tab, content);
                    }
                    if let Some(error) = error {
                        listener.error(&error);
                    }
                    break;
                }
            }
        }
        next = requests.next();
    }
    // Without a request to stop, the process ended by itself.
    Err("it stopped unexpectedly".into())
}

/// Runs addons in new copies of this program.
pub fn separate_process() -> Connect {
    Arc::new(|| {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .arg(HOST_ARGUMENT)
            // The environment can hold secrets, and the addon has no use for it.
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
            if let Some(root) = std::env::var_os("SystemRoot") {
                command.env("SystemRoot", root);
            }
        }
        let mut child = command.spawn()?;
        let missing = || io::Error::other("no connection to the process");
        let input = Box::new(child.stdin.take().ok_or_else(missing)?);
        let output = Box::new(child.stdout.take().ok_or_else(missing)?);
        let child = std::sync::Mutex::new(child);
        let kill = Box::new(move || {
            let mut child = child.lock().unwrap_or_else(|e| e.into_inner());
            // Both fail only if it has already ended.
            let _ = child.kill();
            let _ = child.wait();
        });
        Ok(Connection {
            input,
            output,
            kill,
        })
    })
}
