//! Carries output from a shell to the window without letting either side run
//! away: when the window falls behind, reading stops and the shell has to wait.

use std::{
    io::Read,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

/// Output sent to the window but not yet shown by it.
const MAX_UNSHOWN: usize = 512 * 1024;
/// Output read from the shell but not yet sent.
const MAX_WAITING: usize = 512 * 1024;
const READ_SIZE: usize = 32 * 1024;
/// A pause after each send, so that a burst of small writes travels together.
const GATHER: Duration = Duration::from_millis(4);
/// A program left in the background can hold the terminal open after the shell
/// has gone. This is how long to wait for the last output.
const LAST_OUTPUT_WAIT: Duration = Duration::from_millis(500);

pub enum Event {
    Output(Vec<u8>),
    Exit(u32),
}

#[derive(Default)]
struct State {
    waiting: Vec<u8>,
    unshown: usize,
    reading_ended: bool,
    exit: Option<(u32, Instant)>,
    closed: bool,
}

#[derive(Default)]
pub struct Flow {
    state: Mutex<State>,
    changed: Condvar,
}

impl Flow {
    /// Reads until the terminal closes. After `close`, output is thrown away,
    /// because the system may wait for it to be read.
    pub fn read_from(&self, mut source: impl Read) {
        let mut buffer = vec![0; READ_SIZE];
        loop {
            let count = match source.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => count,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                // Linux reports a closed terminal as an error.
                Err(_) => break,
            };
            let mut state = self.lock();
            while state.waiting.len() >= MAX_WAITING && !state.closed {
                state = self.wait(state);
            }
            if !state.closed {
                state.waiting.extend_from_slice(&buffer[..count]);
                self.changed.notify_all();
            }
        }
        self.lock().reading_ended = true;
        self.changed.notify_all();
    }

    /// Sends output, then the exit, until the session ends or nobody listens.
    pub fn send_to(&self, emit: impl Fn(Event) -> bool) {
        while let Some(event) = self.next() {
            let last = matches!(event, Event::Exit(_));
            if !emit(event) {
                self.close();
            }
            if last {
                return;
            }
            thread::sleep(GATHER);
        }
    }

    fn next(&self) -> Option<Event> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if !state.waiting.is_empty() {
                if state.unshown < MAX_UNSHOWN {
                    let output = std::mem::take(&mut state.waiting);
                    state.unshown += output.len();
                    self.changed.notify_all();
                    return Some(Event::Output(output));
                }
            } else if let Some((code, at)) = state.exit {
                let left = LAST_OUTPUT_WAIT.saturating_sub(at.elapsed());
                if state.reading_ended || left.is_zero() {
                    return Some(Event::Exit(code));
                }
                state = self
                    .changed
                    .wait_timeout(state, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
                continue;
            }
            state = self.wait(state);
        }
    }

    pub fn acknowledge(&self, bytes: usize) {
        let mut state = self.lock();
        state.unshown = state.unshown.saturating_sub(bytes);
        self.changed.notify_all();
    }

    pub fn exited(&self, code: u32) {
        self.lock().exit = Some((code, Instant::now()));
        self.changed.notify_all();
    }

    pub fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        state.waiting = Vec::new();
        self.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};

    use super::*;

    fn start(source: impl Read + Send + 'static) -> (Arc<Flow>, mpsc::Receiver<Event>) {
        let flow = Arc::new(Flow::default());
        let (sender, events) = mpsc::channel();
        let (reading, sending) = (flow.clone(), flow.clone());
        thread::spawn(move || reading.read_from(source));
        thread::spawn(move || sending.send_to(|event| sender.send(event).is_ok()));
        (flow, events)
    }

    #[test]
    fn a_flood_waits_for_the_window_and_loses_nothing() {
        const TOTAL: usize = 8 * 1024 * 1024;
        let (flow, events) = start(std::io::repeat(b'x').take(TOTAL as u64));
        flow.exited(0);

        let quiet = Duration::from_millis(300);
        let mut received = 0;
        while let Ok(Event::Output(bytes)) = events.recv_timeout(quiet) {
            received += bytes.len();
        }
        assert!(received >= MAX_UNSHOWN, "{received}");
        assert!(
            received <= MAX_UNSHOWN + MAX_WAITING + READ_SIZE,
            "{received}"
        );

        flow.acknowledge(received);
        loop {
            match events.recv_timeout(Duration::from_secs(10)).unwrap() {
                Event::Output(bytes) => {
                    received += bytes.len();
                    flow.acknowledge(bytes.len());
                }
                Event::Exit(code) => {
                    assert_eq!((code, received), (0, TOTAL));
                    break;
                }
            }
        }
    }

    /// A terminal held open by a background program.
    struct NeverEnds;

    impl Read for NeverEnds {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            loop {
                thread::park();
            }
        }
    }

    #[test]
    fn exit_is_reported_even_if_the_terminal_stays_open() {
        let (flow, events) = start(NeverEnds);
        flow.exited(5);
        let event = events.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(matches!(event, Event::Exit(5)));
    }

    #[test]
    fn closing_frees_a_blocked_reader() {
        let flow = Arc::new(Flow::default());
        let reading = flow.clone();
        let source = std::io::repeat(b'x').take(4 * 1024 * 1024);
        let reader = thread::spawn(move || reading.read_from(source));
        thread::sleep(Duration::from_millis(100));
        assert!(!reader.is_finished());
        flow.close();
        reader.join().unwrap();
    }
}
