/// Windows: start child console processes without creating a console window.
/// Used for `java -version`, `reg query`, hooks, installers, etc.
#[cfg(windows)]
pub fn hide_console(cmd: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}

#[cfg(not(windows))]
pub fn hide_console(_cmd: &mut std::process::Command) {}

#[cfg(windows)]
pub fn total_memory_mb() -> u64 {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }

    let mut status = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
        status.total_phys / 1_048_576
    } else {
        0
    }
}

#[cfg(not(windows))]
pub fn total_memory_mb() -> u64 {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return 0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            if let Some(kb) = rest.split_whitespace().next() {
                if let Ok(kb) = kb.parse::<u64>() {
                    return kb / 1024;
                }
            }
        }
    }
    0
}

#[cfg(windows)]
mod process_stats {
    use std::ffi::c_void;

    type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    impl FileTime {
        fn value(self) -> u64 {
            ((self.high as u64) << 32) | self.low as u64
        }
    }

    #[repr(C)]
    struct MemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_operations: u64,
        write_operations: u64,
        other_operations: u64,
        read_bytes: u64,
        write_bytes: u64,
        other_bytes: u64,
    }

    #[repr(C)]
    struct ProcessEntry {
        size: u32,
        usage: u32,
        pid: u32,
        default_heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }

    const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const PROCESS_TERMINATE: u32 = 0x0001;
    const PROCESS_VM_READ: u32 = 0x0010;
    const STILL_ACTIVE: u32 = 259;
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: Handle = -1isize as Handle;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetExitCodeProcess(handle: Handle, exit_code: *mut u32) -> i32;
        fn TerminateProcess(handle: Handle, exit_code: u32) -> i32;
        fn GetProcessTimes(
            handle: Handle,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn GetProcessIoCounters(handle: Handle, counters: *mut IoCounters) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        fn Process32FirstW(snapshot: Handle, entry: *mut ProcessEntry) -> i32;
        fn Process32NextW(snapshot: Handle, entry: *mut ProcessEntry) -> i32;
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            free_available: *mut u64,
            total: *mut u64,
            total_free: *mut u64,
        ) -> i32;
    }

    #[link(name = "psapi")]
    extern "system" {
        fn GetProcessMemoryInfo(handle: Handle, counters: *mut MemoryCounters, bytes: u32) -> i32;
    }

    pub struct ProcStats {
        pub cpu_ticks: u64,
        pub mem_bytes: u64,
        pub io_read: u64,
        pub io_write: u64,
    }

    fn process_table() -> Vec<(u32, u32)> {
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot.is_null() || snapshot == INVALID_HANDLE_VALUE {
            return Vec::new();
        }
        let mut entries = Vec::new();
        let mut entry = ProcessEntry {
            size: std::mem::size_of::<ProcessEntry>() as u32,
            usage: 0,
            pid: 0,
            default_heap: 0,
            module: 0,
            threads: 0,
            parent: 0,
            priority: 0,
            flags: 0,
            exe: [0; 260],
        };
        let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
        while ok {
            entries.push((entry.pid, entry.parent));
            entry.size = std::mem::size_of::<ProcessEntry>() as u32;
            ok = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
        }
        unsafe {
            CloseHandle(snapshot);
        }
        entries
    }

    fn process_stats(pid: u32) -> Option<ProcStats> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let mut creation = FileTime::default();
        let mut exit = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        let times_ok =
            unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }
                != 0;
        let mut memory = MemoryCounters {
            cb: std::mem::size_of::<MemoryCounters>() as u32,
            page_fault_count: 0,
            peak_working_set_size: 0,
            working_set_size: 0,
            quota_peak_paged_pool_usage: 0,
            quota_paged_pool_usage: 0,
            quota_peak_non_paged_pool_usage: 0,
            quota_non_paged_pool_usage: 0,
            pagefile_usage: 0,
            peak_pagefile_usage: 0,
        };
        let mem_ok = unsafe {
            GetProcessMemoryInfo(
                handle,
                &mut memory,
                std::mem::size_of::<MemoryCounters>() as u32,
            )
        } != 0;
        let mut io = IoCounters::default();
        let io_ok = unsafe { GetProcessIoCounters(handle, &mut io) } != 0;
        unsafe {
            CloseHandle(handle);
        }
        if !times_ok && !mem_ok && !io_ok {
            return None;
        }
        Some(ProcStats {
            cpu_ticks: if times_ok {
                kernel.value().saturating_add(user.value())
            } else {
                0
            },
            mem_bytes: if mem_ok {
                memory.working_set_size as u64
            } else {
                0
            },
            io_read: if io_ok { io.read_bytes } else { 0 },
            io_write: if io_ok { io.write_bytes } else { 0 },
        })
    }

    pub fn tree_stats(root: u32) -> Option<ProcStats> {
        let table = process_table();
        let mut pids = vec![root];
        let mut index = 0;
        while index < pids.len() {
            let parent = pids[index];
            for (pid, process_parent) in &table {
                if *process_parent == parent && !pids.contains(pid) {
                    pids.push(*pid);
                }
            }
            index += 1;
            if index > 64 {
                break;
            }
        }
        let mut total = ProcStats {
            cpu_ticks: 0,
            mem_bytes: 0,
            io_read: 0,
            io_write: 0,
        };
        let mut found = false;
        for pid in pids {
            let Some(stats) = process_stats(pid) else {
                continue;
            };
            found = true;
            total.cpu_ticks = total.cpu_ticks.saturating_add(stats.cpu_ticks);
            total.mem_bytes = total.mem_bytes.saturating_add(stats.mem_bytes);
            total.io_read = total.io_read.saturating_add(stats.io_read);
            total.io_write = total.io_write.saturating_add(stats.io_write);
        }
        found.then_some(total)
    }

    pub fn process_start_unix(pid: u32) -> Option<u64> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let mut exit_code = 0u32;
        let alive =
            unsafe { GetExitCodeProcess(handle, &mut exit_code) } != 0 && exit_code == STILL_ACTIVE;
        let mut creation = FileTime::default();
        let mut exit = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        let times_ok = alive
            && unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }
                != 0;
        unsafe {
            CloseHandle(handle);
        }
        if !times_ok {
            return None;
        }
        let unix_100ns = creation
            .value()
            .saturating_sub(11_644_473_600u64.saturating_mul(10_000_000));
        Some(unix_100ns / 10_000_000)
    }

    pub fn process_alive(pid: u32) -> bool {
        process_start_unix(pid).is_some()
    }

    pub fn terminate_process(pid: u32) -> bool {
        let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
        if handle.is_null() {
            return false;
        }
        let ok = unsafe { TerminateProcess(handle, 1) } != 0;
        unsafe {
            CloseHandle(handle);
        }
        ok
    }

    pub fn disk_space(path: &std::path::Path) -> Option<(u64, u64)> {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut free_available = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_available,
                &mut total,
                &mut total_free,
            )
        } != 0;
        ok.then_some((total, total_free))
    }

    use std::os::windows::ffi::OsStrExt;
}

#[cfg(windows)]
pub use process_stats::{
    disk_space, process_alive, process_start_unix, terminate_process,
    tree_stats as process_tree_stats,
};

#[cfg(not(windows))]
pub fn process_start_unix(_pid: u32) -> Option<u64> {
    None
}

#[cfg(not(windows))]
pub fn process_alive(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(not(windows))]
pub fn terminate_process(pid: u32) -> bool {
    std::process::Command::new("kill")
        .arg(pid.to_string())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub struct ProcStats {
    pub cpu_ticks: u64,
    pub mem_bytes: u64,
    pub io_read: u64,
    pub io_write: u64,
}

#[cfg(not(windows))]
pub fn process_tree_stats(_root: u32) -> Option<ProcStats> {
    None
}

#[cfg(not(windows))]
pub fn disk_space(_path: &std::path::Path) -> Option<(u64, u64)> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn process_tree_stats_reads_self() {
        let stats = crate::win::process_tree_stats(std::process::id()).expect("process stats");
        assert!(stats.mem_bytes > 0);
        assert!(stats.cpu_ticks > 0);
    }

    #[test]
    fn process_start_unix_reads_self() {
        let pid = std::process::id();
        let started = crate::win::process_start_unix(pid).expect("process start time");
        let now = crate::model::now_secs();
        assert!(started <= now);
        assert!(now.saturating_sub(started) < 3600);
        assert!(crate::win::process_alive(pid));
        assert!(crate::win::process_start_unix(u32::MAX).is_none());
    }

    #[test]
    fn disk_space_reads_system_drive() {
        let (total, _free) =
            crate::win::disk_space(std::path::Path::new("C:\\")).expect("disk space");
        assert!(total > 0);
    }
}

#[cfg(windows)]
mod single_instance {
    use std::ffi::c_void;

    type Handle = *mut c_void;
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const SW_RESTORE: i32 = 9;
    const SW_SHOW: i32 = 5;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attributes: *mut c_void, initial_owner: i32, name: *const u16) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetLastError() -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> Handle;
        fn ShowWindow(window: Handle, command: i32) -> i32;
        fn SetForegroundWindow(window: Handle) -> i32;
        fn IsIconic(window: Handle) -> i32;
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub struct SingleInstanceGuard {
        handle: Handle,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }

    pub fn acquire() -> Option<SingleInstanceGuard> {
        let name = wide("Local\\FerrumLauncher_SingleInstance");
        let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Some(SingleInstanceGuard { handle });
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                CloseHandle(handle);
            }
            None
        } else {
            Some(SingleInstanceGuard { handle })
        }
    }

    pub fn focus_existing() {
        let title = wide("Ferrum Launcher");
        let window = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        if window.is_null() {
            return;
        }
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            } else {
                ShowWindow(window, SW_SHOW);
            }
            SetForegroundWindow(window);
        }
    }
}

#[cfg(windows)]
pub use single_instance::{
    acquire as acquire_single_instance, focus_existing as focus_existing_window,
};

#[cfg(not(windows))]
pub struct SingleInstanceGuard;

#[cfg(not(windows))]
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    Some(SingleInstanceGuard)
}

#[cfg(not(windows))]
pub fn focus_existing_window() {}

/// Places an RGBA image on the Windows clipboard as a 24-bit DIB.
#[cfg(windows)]
pub fn clipboard_set_image(width: u32, height: u32, rgba: &[u8]) -> bool {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
    }
    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(owner: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }

    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgba.len() < w.saturating_mul(h).saturating_mul(4) {
        return false;
    }
    let stride = (w * 3 + 3) & !3;
    let Some(image_size) = stride.checked_mul(h) else {
        return false;
    };
    let total = 40 + image_size;
    unsafe {
        let mem = GlobalAlloc(0x0002, total); // GMEM_MOVEABLE
        if mem.is_null() {
            return false;
        }
        let ptr = GlobalLock(mem) as *mut u8;
        if ptr.is_null() {
            GlobalFree(mem);
            return false;
        }
        std::ptr::write_bytes(ptr, 0, total);
        *(ptr as *mut u32) = 40; // biSize
        *(ptr.add(4) as *mut i32) = w as i32; // biWidth
        *(ptr.add(8) as *mut i32) = h as i32; // biHeight (bottom-up)
        *(ptr.add(12) as *mut u16) = 1; // biPlanes
        *(ptr.add(14) as *mut u16) = 24; // biBitCount
        *(ptr.add(20) as *mut u32) = image_size as u32;
        for y in 0..h {
            let src_y = h - 1 - y;
            let dst_row = ptr.add(40 + y * stride);
            let src_row = rgba.as_ptr().add(src_y * w * 4);
            for x in 0..w {
                let src = src_row.add(x * 4);
                let alpha = *src.add(3) as u32;
                let dst = dst_row.add(x * 3);
                *dst = ((*src.add(2) as u32 * alpha) / 255) as u8;
                *dst.add(1) = ((*src.add(1) as u32 * alpha) / 255) as u8;
                *dst.add(2) = ((*src.add(0) as u32 * alpha) / 255) as u8;
            }
        }
        GlobalUnlock(mem);
        let mut opened = false;
        for _ in 0..6 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if !opened {
            GlobalFree(mem);
            return false;
        }
        let ok = EmptyClipboard() != 0 && !SetClipboardData(8, mem).is_null(); // CF_DIB
        CloseClipboard();
        if !ok {
            GlobalFree(mem);
        }
        ok
    }
}

#[cfg(not(windows))]
pub fn clipboard_set_image(_width: u32, _height: u32, _rgba: &[u8]) -> bool {
    false
}
