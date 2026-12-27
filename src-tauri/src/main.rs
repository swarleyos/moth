#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // MOTH runs each addon in another copy of itself, which never opens a window.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == moth_lib::HOST_ARGUMENT)
    {
        moth_lib::run_addon_host();
    } else {
        moth_lib::run();
    }
}
