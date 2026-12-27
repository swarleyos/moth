//! One shell in one pseudo-terminal: ConPTY on Windows, a PTY on Linux.

use std::{
    io::Write,
    path::Path,
    sync::{Arc, Mutex, PoisonError, mpsc},
    thread,
};

use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

use super::{
    Size,
    flow::{Event, Flow},
};

/// Set to `None` to close the terminal.
type Master = Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>;

pub struct Session {
    input: mpsc::Sender<Vec<u8>>,
    master: Master,
    killer: Box<dyn ChildKiller + Send + Sync>,
    flow: Arc<Flow>,
}

impl Session {
    pub fn start(
        program: &Path,
        args: &[String],
        folder: &Path,
        size: Size,
        emit: impl Fn(Event) -> bool + Send + 'static,
    ) -> anyhow::Result<Self> {
        let pair = native_pty_system().openpty(pty_size(size))?;
        let mut command = CommandBuilder::new(program);
        command.args(args);
        command.cwd(folder);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        command.env("TERM_PROGRAM", "MOTH");

        let mut child = pair.slave.spawn_command(command)?;
        // While this side is open, the end of the output is never reported.
        drop(pair.slave);
        let killer = child.clone_killer();
        let output = pair.master.try_clone_reader()?;
        let mut writer = pair.master.take_writer()?;
        let master: Master = Arc::new(Mutex::new(Some(pair.master)));
        let flow = Arc::new(Flow::default());

        // Writing waits when a program is not reading its input, so it has a thread.
        let (input, pending) = mpsc::channel::<Vec<u8>>();
        thread::spawn(move || {
            for data in pending {
                if writer
                    .write_all(&data)
                    .and_then(|()| writer.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let reading = flow.clone();
        thread::spawn(move || reading.read_from(output));
        let sending = flow.clone();
        thread::spawn(move || sending.send_to(emit));
        let (exited, console) = (flow.clone(), master.clone());
        thread::spawn(move || {
            let code = child.wait().map_or(1, |status| status.exit_code());
            // Windows ends the output only when the console closes.
            drop(take(&console));
            exited.exited(code);
        });

        Ok(Self {
            input,
            master,
            killer,
            flow,
        })
    }

    pub fn write(&self, data: Vec<u8>) {
        // Fails only if the shell has gone.
        let _ = self.input.send(data);
    }

    pub fn resize(&self, size: Size) {
        let master = self.master.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(Err(error)) = master.as_ref().map(|m| m.resize(pty_size(size))) {
            tracing::warn!(%error, "could not resize a terminal");
        }
    }

    pub fn acknowledge(&self, bytes: usize) {
        self.flow.acknowledge(bytes);
    }

    /// Closing the console tells every program in it to end. The shell is then
    /// ended directly, in case it ignores that.
    pub fn close(mut self) {
        self.flow.close();
        drop(take(&self.master));
        // On Windows this library returns an error when it succeeds.
        let _ = self.killer.kill();
    }
}

/// Takes the terminal out before it is dropped, so the lock is not held meanwhile.
fn take(master: &Master) -> Option<Box<dyn MasterPty + Send>> {
    master.lock().unwrap_or_else(PoisonError::into_inner).take()
}

fn pty_size(Size { cols, rows }: Size) -> PtySize {
    PtySize {
        cols: cols.clamp(2, 1000),
        rows: rows.clamp(1, 1000),
        pixel_width: 0,
        pixel_height: 0,
    }
}
