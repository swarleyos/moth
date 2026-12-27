//! The programs installed on this computer, and opening them for the user.
//!
//! A program can only be named by its id in the system's own list. Nothing here
//! takes a path or a command, so nobody can use it to run something else.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Program {
    pub id: String,
    pub name: String,
}

#[cfg(windows)]
pub use windows_apps::{list, open};

#[cfg(windows)]
mod windows_apps {
    use std::{ffi::c_void, thread};

    use windows::{
        Win32::{
            System::Com::{
                COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
            },
            UI::{
                Shell::{
                    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem,
                    KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI, SEE_MASK_IDLIST, SEE_MASK_NOASYNC,
                    SHELLEXECUTEINFOW, SHGetIDListFromObject, SHGetKnownFolderItem, SIGDN,
                    SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, ShellExecuteExW,
                },
                WindowsAndMessaging::SW_SHOWNORMAL,
            },
        },
        core::Result,
    };

    use super::Program;

    /// Everything in the Start menu, sorted by name.
    pub fn list() -> std::result::Result<Vec<Program>, String> {
        let mut programs = on_shell_thread(|| {
            let mut programs = Vec::new();
            each(|item| {
                // One that cannot be named cannot be shown either.
                if let (Ok(id), Ok(name)) = (id(item), text(item, SIGDN_NORMALDISPLAY)) {
                    programs.push(Program { id, name });
                }
                Ok(true)
            })?;
            Ok(programs)
        })?;
        programs.sort_by_cached_key(|program| (program.name.to_lowercase(), program.id.clone()));
        programs.dedup_by(|a, b| a.id == b.id);
        Ok(programs)
    }

    /// Opens a program from the list, as if from the Start menu.
    pub fn open(wanted: &str) -> std::result::Result<(), String> {
        let wanted = wanted.to_owned();
        let found = on_shell_thread(move || {
            let mut found = false;
            each(|item| {
                found = id(item).is_ok_and(|id| id == wanted);
                if found {
                    start(item)?;
                }
                Ok(!found)
            })?;
            Ok(found)
        })?;
        if found {
            Ok(())
        } else {
            Err("this program is no longer installed".into())
        }
    }

    /// The shell's objects need a thread that is set up for them.
    fn on_shell_thread<T: Send + 'static>(
        work: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> std::result::Result<T, String> {
        let thread = thread::spawn(move || {
            // SAFETY: this new thread has not set up COM yet, and only the success
            // of that is undone. `work` has dropped its objects by then.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
            let result = work();
            unsafe { CoUninitialize() };
            result
        });
        let result = thread
            .join()
            .map_err(|_| "Windows' list of programs failed")?;
        result.map_err(|error| error.message())
    }

    /// Visits programs until `visit` returns `false`.
    fn each(mut visit: impl FnMut(&IShellItem) -> Result<bool>) -> Result<()> {
        // SAFETY: plain COM calls on objects that these variables keep alive.
        let items: IEnumShellItems = unsafe {
            let folder: IShellItem =
                SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            folder.BindToHandler(None, &BHID_EnumItems)?
        };
        loop {
            let mut next = [None];
            // SAFETY: `next` has room for the one item that is asked for.
            unsafe { items.Next(&mut next, None)? };
            match &next[0] {
                Some(item) if visit(item)? => {}
                _ => return Ok(()),
            }
        }
    }

    fn id(item: &IShellItem) -> Result<String> {
        text(item, SIGDN_PARENTRELATIVEPARSING)
    }

    fn text(item: &IShellItem, kind: SIGDN) -> Result<String> {
        // SAFETY: Windows returns a text that ends in zero, which is ours to free.
        unsafe {
            let name = item.GetDisplayName(kind)?;
            let text = String::from_utf16_lossy(name.as_wide());
            CoTaskMemFree(Some(name.0.cast()));
            Ok(text)
        }
    }

    fn start(item: &IShellItem) -> Result<()> {
        // SAFETY: the item list is freed after the only call that uses it, and the
        // structure says its own size.
        unsafe {
            let list = SHGetIDListFromObject(item)?;
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                nShow: SW_SHOWNORMAL.0,
                lpIDList: list.cast::<c_void>(),
                ..Default::default()
            };
            let result = ShellExecuteExW(&mut info);
            CoTaskMemFree(Some(list.cast()));
            result
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn lists_programs_and_opens_nothing_else() {
            let programs = list().unwrap();
            assert!(!programs.is_empty());
            assert!(
                programs
                    .iter()
                    .all(|p| !p.id.is_empty() && !p.name.is_empty())
            );
            for other in ["", "C:\\Windows\\System32\\cmd.exe", "cmd", "..\\cmd.exe"] {
                assert!(open(other).unwrap_err().contains("no longer installed"));
            }
        }
    }
}

#[cfg(not(windows))]
pub fn list() -> Result<Vec<Program>, String> {
    Err("MOTH can only list programs on Windows so far".into())
}

#[cfg(not(windows))]
pub fn open(_: &str) -> Result<(), String> {
    Err("MOTH can only open programs on Windows so far".into())
}
