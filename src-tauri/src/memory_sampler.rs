use std::sync::Mutex;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

pub struct MemoryMonitor {
    system: Mutex<System>,
    current_pid: u32,
}

#[cfg(target_os = "windows")]
pub fn trim_process_memory() -> bool {
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32EmptyWorkingSet(hProcess: isize) -> i32;
    }
    unsafe {
        let handle = GetCurrentProcess();
        K32EmptyWorkingSet(handle) != 0
    }
}

#[cfg(target_os = "windows")]
pub fn trim_process_by_pid(pid: u32) -> bool {
    extern "system" {
        fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> isize;
        fn K32EmptyWorkingSet(hProcess: isize) -> i32;
        fn CloseHandle(hObject: isize) -> i32;
    }
    const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
    const PROCESS_SET_QUOTA: u32 = 0x0100;

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
        if handle != 0 {
            let res = K32EmptyWorkingSet(handle);
            CloseHandle(handle);
            return res != 0;
        }
    }
    false
}

#[cfg(not(target_os = "windows"))]
pub fn trim_process_memory() -> bool {
    true
}

#[cfg(not(target_os = "windows"))]
pub fn trim_process_by_pid(_pid: u32) -> bool {
    true
}

fn get_all_aether_pids(sys: &System, root_pid: Pid) -> Vec<Pid> {
    let mut result = Vec::new();
    let mut visited = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(root_pid);
    visited.insert(root_pid);

    // 1. Recursive BFS search down from root Tauri application
    while let Some(current_parent) = queue.pop_front() {
        for (pid, process) in sys.processes() {
            if process.parent() == Some(current_parent) && !visited.contains(pid) {
                visited.insert(*pid);
                result.push(*pid);
                queue.push_back(*pid);
            }
        }
    }

    // 2. Identify any WebView2 processes tied to this AetherBrowser instance
    // (Edge WebView2 creates independent COM processes that reference the user-data-dir)
    for (pid, process) in sys.processes() {
        if !visited.contains(pid) {
            let name = process.name().to_string_lossy().to_lowercase();
            if name.contains("msedgewebview2") || name.contains("aether") {
                let matches_cmd = process.cmd().iter().any(|arg| arg.to_string_lossy().contains("AetherBrowser"));
                if matches_cmd || process.parent() == Some(root_pid) {
                    visited.insert(*pid);
                    result.push(*pid);
                }
            }
        }
    }

    result
}

impl MemoryMonitor {
    pub fn new() -> Self {
        let current_pid = std::process::id();
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            ProcessRefreshKind::everything(),
        );

        // Active background working-set compactor thread:
        // Runs every 3 seconds to aggressively trim dormant working sets across the parent
        // application and all WebView2 renderer/GPU/utility processes without killing them.
        let parent_pid_u32 = current_pid;
        std::thread::spawn(move || {
            let mut bg_sys = System::new();
            let parent_pid = Pid::from_u32(parent_pid_u32);
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3));
                bg_sys.refresh_processes_specifics(
                    ProcessesToUpdate::All,
                    ProcessRefreshKind::everything(),
                );
                trim_process_memory();
                let pids = get_all_aether_pids(&bg_sys, parent_pid);
                for pid in pids {
                    trim_process_by_pid(pid.as_u32());
                }
            }
        });

        Self {
            system: Mutex::new(sys),
            current_pid,
        }
    }

    /// Returns (app_memory_mb, total_system_memory_mb, used_system_memory_mb)
    pub fn get_memory_stats(&self) -> (f64, f64, f64) {
        let mut sys = self.system.lock().unwrap();
        sys.refresh_memory();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            ProcessRefreshKind::everything(),
        );

        let parent_pid = Pid::from_u32(self.current_pid);
        let descendants = get_all_aether_pids(&sys, parent_pid);
        let mut total_app_bytes: u64 = 0;

        if let Some(proc) = sys.process(parent_pid) {
            total_app_bytes += proc.memory();
        }

        for pid in descendants {
            if let Some(proc) = sys.process(pid) {
                total_app_bytes += proc.memory();
            }
        }

        let app_mb = (total_app_bytes as f64) / (1024.0 * 1024.0);
        let total_sys_mb = (sys.total_memory() as f64) / (1024.0 * 1024.0);
        let used_sys_mb = (sys.used_memory() as f64) / (1024.0 * 1024.0);

        (app_mb, total_sys_mb, used_sys_mb)
    }

    pub fn purge_memory(&self) -> bool {
        let mut sys = self.system.lock().unwrap();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            ProcessRefreshKind::everything(),
        );

        let parent_pid = Pid::from_u32(self.current_pid);
        let descendants = get_all_aether_pids(&sys, parent_pid);

        // Trim main application
        let mut success = trim_process_memory();

        // Trim all WebView2 child processes
        for cpid in descendants {
            if trim_process_by_pid(cpid.as_u32()) {
                success = true;
            }
        }

        success
    }
}
