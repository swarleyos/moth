//! Plain text on the system clipboard.

use std::sync::{Mutex, PoisonError};

use arboard::{Clipboard as System, Error};

/// Kept open, because on Linux copied text belongs to the program that copied it.
#[derive(Default)]
pub struct Clipboard(Mutex<Option<System>>);

impl Clipboard {
    /// Empty if the clipboard holds something other than text.
    pub fn read(&self) -> Result<String, Error> {
        match self.with(System::get_text) {
            Err(Error::ContentNotAvailable) => Ok(String::new()),
            result => result,
        }
    }

    pub fn write(&self, text: String) -> Result<(), Error> {
        self.with(|system| system.set_text(text))
    }

    fn with<T>(&self, run: impl FnOnce(&mut System) -> Result<T, Error>) -> Result<T, Error> {
        let mut system = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match &mut *system {
            Some(system) => run(system),
            empty => run(empty.insert(System::new()?)),
        }
    }
}
