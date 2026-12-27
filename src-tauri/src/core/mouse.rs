//! Clicks the mouse for the user, wherever the pointer is.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    Left,
    Right,
    Middle,
}

/// Returns `false`, without clicking, while the pointer is over MOTH. Otherwise
/// an addon could press MOTH's buttons, such as the ones that allow it more.
#[cfg(windows)]
pub fn click(button: Button, double: bool) -> Result<bool, String> {
    use windows_sys::Win32::{
        Foundation::POINT,
        UI::{
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
                MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
                MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput,
            },
            WindowsAndMessaging::{
                GA_ROOTOWNER, GetAncestor, GetCursorPos, GetSystemMetrics,
                GetWindowThreadProcessId, SM_SWAPBUTTON, WindowFromPoint,
            },
        },
    };

    let mut point = POINT { x: 0, y: 0 };
    let mut owner = 0;
    // SAFETY: both pointers are to local variables that outlive the calls, and
    // these functions accept a window that has just closed.
    let (found, swapped) = unsafe {
        let found = GetCursorPos(&mut point) != 0;
        // The page belongs to WebView2's process, but the window around it is MOTH's.
        let window = GetAncestor(WindowFromPoint(point), GA_ROOTOWNER);
        GetWindowThreadProcessId(window, &mut owner);
        (found, GetSystemMetrics(SM_SWAPBUTTON) != 0)
    };
    if !found {
        return Err("Windows does not say where the pointer is".into());
    }
    if owner == std::process::id() {
        return Ok(false);
    }

    let left = (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP);
    let right = (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP);
    // Windows wants the physical button here.
    let (down, up) = match (button, swapped) {
        (Button::Left, false) | (Button::Right, true) => left,
        (Button::Right, false) | (Button::Left, true) => right,
        (Button::Middle, _) => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    };
    let input = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [input(down), input(up), input(down), input(up)];
    let count: u32 = if double { 4 } else { 2 };
    // SAFETY: `count` is at most the number of inputs, and the size is of one of them.
    let sent = unsafe { SendInput(count, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    if sent == count {
        Ok(true)
    } else {
        Err("Windows did not accept the click".into())
    }
}

#[cfg(not(windows))]
pub fn click(_: Button, _: bool) -> Result<bool, String> {
    Err("MOTH can only click on Windows so far".into())
}
