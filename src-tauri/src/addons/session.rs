//! What a running addon keeps going between requests: its timers and its sound.
//! It all ends with the addon.

use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use super::{protocol::ToAddon, runtime::Inbox};
use crate::core::audio::{Player, Track};

const MAX_TIMERS: usize = 20;
const FASTEST: Duration = Duration::from_millis(10);
const SLOWEST: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Session {
    inbox: Inbox,
    /// Dropping a sender ends its timer.
    timers: Mutex<HashMap<u32, Sender<()>>>,
    player: Mutex<Player>,
}

impl Session {
    pub fn new(inbox: Inbox) -> Self {
        Self {
            inbox,
            timers: Mutex::default(),
            player: Mutex::default(),
        }
    }

    pub fn start_timer(&self, id: u32, milliseconds: f64) -> Result<(), String> {
        let every = Duration::try_from_secs_f64(milliseconds / 1000.0)
            .map_err(|_| "a timer needs a number of milliseconds")?
            .clamp(FASTEST, SLOWEST);
        let mut timers = self.timers.lock().unwrap_or_else(PoisonError::into_inner);
        if timers.len() == MAX_TIMERS && !timers.contains_key(&id) {
            return Err(format!("an addon can have at most {MAX_TIMERS} timers"));
        }
        timers.insert(id, run_timer(self.inbox.clone(), id, every));
        Ok(())
    }

    pub fn stop_timer(&self, id: u32) {
        let mut timers = self.timers.lock().unwrap_or_else(PoisonError::into_inner);
        timers.remove(&id);
    }

    pub fn player(&self) -> MutexGuard<'_, Player> {
        self.player.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn play(&self, path: &Path) -> Result<Track, String> {
        let inbox = self.inbox.clone();
        self.player().play(path, move |track| {
            inbox.send(ToAddon::AudioEnded { track });
        })
    }

    pub fn end(&self) {
        let mut timers = self.timers.lock().unwrap_or_else(PoisonError::into_inner);
        timers.clear();
        self.player().stop();
    }
}

fn run_timer(inbox: Inbox, id: u32, every: Duration) -> Sender<()> {
    // Windows is only accurate to about 16 ms when waiting for a channel, but
    // not when sleeping. So this waits for most of the time and sleeps the rest.
    const SLEEP: Duration = Duration::from_millis(20);
    let (cancel, cancelled) = mpsc::channel();
    thread::spawn(move || {
        let waiting = Arc::new(AtomicBool::new(false));
        let mut due = Instant::now() + every;
        loop {
            let left = due.saturating_duration_since(Instant::now());
            match cancelled.recv_timeout(left.saturating_sub(SLEEP)) {
                Err(RecvTimeoutError::Timeout) => {}
                _ => break,
            }
            thread::sleep(due.saturating_duration_since(Instant::now()));
            // A slow addon misses turns, so they cannot pile up.
            if !waiting.swap(true, Ordering::SeqCst) {
                inbox.tick(id, waiting.clone());
            }
            due = (due + every).max(Instant::now());
        }
    });
    cancel
}
