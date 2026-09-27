// Prevents terminal console window on Windows
#![windows_subsystem = "windows"]

#[cfg(windows)]
fn check_single_instance() -> bool {
    use std::ffi::CString;
    extern "system" {
        fn CreateMutexA(lpMutexAttributes: *mut std::ffi::c_void, bInitialOwner: i32, lpName: *const i8) -> isize;
        fn GetLastError() -> u32;
    }
    const ERROR_ALREADY_EXISTS: u32 = 183;
    let name = CString::new("AetherBrowserSingleInstanceMutex_DefaultUser").unwrap();
    let handle = unsafe { CreateMutexA(std::ptr::null_mut(), 1, name.as_ptr()) };
    if handle == 0 || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return false;
    }
    true
}

#[cfg(windows)]
fn forward_url_to_running_instance(url: &str) -> bool {
    use std::io::Write;
    use std::net::TcpStream;
    if let Ok(mut stream) = TcpStream::connect("127.0.0.1:49271") {
        let _ = writeln!(stream, "{}", url);
        return true;
    }
    false
}

fn main() {
    #[cfg(windows)]
    if !check_single_instance() {
        // If an instance is already running and a URL was passed (from Messenger, Discord, email, or terminal),
        // forward it to the active browser instance via local IPC loopback before exiting.
        let args: Vec<String> = std::env::args().collect();
        for arg in args.into_iter().skip(1) {
            let trimmed = arg.trim();
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                forward_url_to_running_instance(trimmed);
                break;
            }
        }
        return;
    }
    tauri_app_lib::run()
}
