//! Real shells running in pseudo-terminals.
//!
//! Only the main window may start one; see `capabilities/terminal.json`. The
//! window cannot choose the program: it comes from the user's settings.

mod flow;
mod session;
mod shell;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use serde::Serialize;

pub use flow::Event;
use session::Session;

use crate::core::config::TerminalSettings;

/// How long quitting waits for shells to close. The system ends any that remain.
const QUIT_WAIT: Duration = Duration::from_secs(2);

/// Makes Ctrl+C work in shells however MOTH was started. Windows programs can be
/// told to ignore it, and everything they start inherits that.
pub fn allow_interrupts() {
    #[cfg(windows)]
    // SAFETY: with no handler function, this only clears a flag of this process.
    unsafe {
        windows_sys::Win32::System::Console::SetConsoleCtrlHandler(None, 0);
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TerminalError {
    #[error("The shell \"{0}\" was not found. Check terminal.shell in Settings.")]
    ShellNotFound(String),
    #[error("The start folder {0} does not exist. Check terminal.start_directory in Settings.")]
    NoStartDirectory(PathBuf),
    #[error("Could not start {shell}: {reason}")]
    Start { shell: String, reason: String },
}

#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Serialize)]
pub struct Opened {
    id: u32,
    /// The shell's name, used as the tab's first title.
    shell: String,
}

#[derive(Default)]
pub struct Terminals {
    sessions: Mutex<HashMap<u32, Session>>,
    next_id: AtomicU32,
}

impl Terminals {
    /// Starts a shell. `emit` receives its output and then its exit. It returns
    /// false once nobody is listening.
    pub fn open(
        &self,
        settings: &TerminalSettings,
        size: Size,
        emit: impl Fn(Event) -> bool + Send + 'static,
    ) -> Result<Opened, TerminalError> {
        let program = shell::program(&settings.shell)?;
        let folder = shell::start_directory(&settings.start_directory)?;
        let name = shell::display_name(&program);
        let session = Session::start(&program, &settings.shell_args, &folder, size, emit).map_err(
            |error| TerminalError::Start {
                shell: name.clone(),
                reason: format!("{error:#}"),
            },
        )?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.lock().insert(id, session);
        tracing::info!(id, shell = %name, "terminal opened");
        Ok(Opened { id, shell: name })
    }

    // Calls for a session that has just ended are normal, so they do nothing.

    pub fn write(&self, id: u32, data: String) {
        if let Some(session) = self.lock().get(&id) {
            session.write(data.into_bytes());
        }
    }

    pub fn resize(&self, id: u32, size: Size) {
        if let Some(session) = self.lock().get(&id) {
            session.resize(size);
        }
    }

    /// Records that the window has dealt with `bytes` of output.
    pub fn acknowledge(&self, id: u32, bytes: usize) {
        if let Some(session) = self.lock().get(&id) {
            session.acknowledge(bytes);
        }
    }

    /// Ends a session and the programs running in it.
    pub fn close(&self, id: u32) {
        let session = self.lock().remove(&id);
        if let Some(session) = session {
            tracing::info!(id, "terminal closed");
            // Closing a console can wait for its programs, so do not hold up the caller.
            thread::spawn(move || session.close());
        }
    }

    pub fn close_all(&self) {
        let sessions: Vec<_> = self.lock().drain().collect();
        let (done, closed) = mpsc::channel();
        let count = sessions.len();
        for (_, session) in sessions {
            let done = done.clone();
            thread::spawn(move || {
                session.close();
                let _ = done.send(());
            });
        }
        for _ in 0..count {
            if closed.recv_timeout(QUIT_WAIT).is_err() {
                tracing::warn!("a terminal did not close in time");
                break;
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u32, Session>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, Condvar},
        time::Instant,
    };

    use super::*;

    const SIZE: Size = Size { cols: 90, rows: 30 };

    /// The output so far, and the exit code.
    type Seen = (Mutex<(String, Option<u32>)>, Condvar);

    /// Stands in for the window: collects output and answers cursor queries.
    struct Window {
        terminals: Arc<Terminals>,
        id: u32,
        seen: Arc<Seen>,
    }

    fn plain_shell() -> TerminalSettings {
        TerminalSettings {
            shell: if cfg!(windows) { "cmd.exe" } else { "sh" }.into(),
            ..TerminalSettings::default()
        }
    }

    impl Window {
        fn open(settings: &TerminalSettings) -> Self {
            let terminals = Arc::new(Terminals::default());
            let seen = Arc::new((Mutex::new((String::new(), None)), Condvar::new()));
            let (answer, queries) = mpsc::channel();
            let sink = seen.clone();
            let opened = terminals
                .open(settings, SIZE, move |event| {
                    let mut state = sink.0.lock().unwrap();
                    match event {
                        Event::Output(bytes) => {
                            let text = String::from_utf8_lossy(&bytes);
                            // ConPTY asks where the cursor is, and waits for the answer.
                            if text.contains("\x1b[6n") {
                                let _ = answer.send(());
                            }
                            state.0.push_str(&text);
                        }
                        Event::Exit(code) => state.1 = Some(code),
                    }
                    sink.1.notify_all();
                    true
                })
                .unwrap();
            let id = opened.id;
            let replies = terminals.clone();
            thread::spawn(move || {
                for () in queries {
                    replies.write(id, "\x1b[1;1R".into());
                }
            });
            Self {
                terminals,
                id,
                seen,
            }
        }

        fn run(&self, command: &str) {
            self.terminals.write(self.id, format!("{command}\r"));
        }

        fn wait(&self, what: &str, check: impl Fn(&str, Option<u32>) -> bool) {
            let deadline = Instant::now() + Duration::from_secs(20);
            let mut state = self.seen.0.lock().unwrap();
            while !check(&state.0, state.1) {
                let left = deadline.saturating_duration_since(Instant::now());
                assert!(!left.is_zero(), "no {what}; saw {:?}", *state);
                state = self.seen.1.wait_timeout(state, left).unwrap().0;
            }
        }
    }

    #[test]
    fn a_real_shell_computes_answers_and_reports_its_exit_code() {
        let window = Window::open(&plain_shell());
        window.run(if cfg!(windows) {
            "set /a 1200+34"
        } else {
            "echo $((1200+34))"
        });
        window.wait("sum", |text, _| text.contains("1234"));
        window.run("exit 3");
        window.wait("exit code", |_, exit| exit == Some(3));
    }

    #[test]
    fn programs_see_the_new_size() {
        let window = Window::open(&plain_shell());
        window.terminals.resize(
            window.id,
            Size {
                cols: 101,
                rows: 33,
            },
        );
        window.run(if cfg!(windows) {
            "mode con"
        } else {
            "stty size"
        });
        window.wait("width", |text, _| text.contains("101"));
        window.terminals.close(window.id);
    }

    #[test]
    fn starts_in_the_chosen_folder() {
        let folder = tempfile::Builder::new()
            .prefix("mothdir")
            .tempdir()
            .unwrap();
        let settings = TerminalSettings {
            start_directory: folder.path().to_string_lossy().into(),
            ..plain_shell()
        };
        let window = Window::open(&settings);
        window.run(if cfg!(windows) { "cd" } else { "pwd" });
        window.wait("folder", |text, _| text.contains("mothdir"));
        window.run("exit");
        window.wait("exit", |_, exit| exit.is_some());
    }

    #[test]
    fn mistakes_in_settings_are_explained() {
        let open = |settings| {
            Terminals::default()
                .open(&settings, SIZE, |_| true)
                .unwrap_err()
                .to_string()
        };
        let missing_shell = TerminalSettings {
            shell: "no-such-shell".into(),
            ..plain_shell()
        };
        assert!(open(missing_shell).contains("no-such-shell"));
        let missing_folder = TerminalSettings {
            start_directory: "/no/such/folder".into(),
            ..plain_shell()
        };
        assert!(open(missing_folder).contains("folder"));
    }

    #[test]
    fn calls_for_ended_sessions_do_nothing() {
        let terminals = Terminals::default();
        terminals.write(7, "x".into());
        terminals.resize(7, SIZE);
        terminals.acknowledge(7, 1);
        terminals.close(7);
        terminals.close_all();
    }
}
