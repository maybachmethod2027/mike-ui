#[cfg(windows)]
pub fn read() -> Option<String> {
    clipboard_win::get_clipboard_string().ok()
}

#[cfg(windows)]
pub fn write(text: &str) {
    let _ = clipboard_win::set_clipboard_string(text);
}

#[cfg(not(windows))]
pub fn read() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn write(_text: &str) {}
