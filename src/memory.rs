//! Memory in MB: (private, resident). Private is what the app really takes; resident also includes the system
//! libraries it shares with other programs.

/// Linux's malloc keeps what the app frees in case it asks again: a separate heap per thread, and the big
/// blocks, like the audio of each message. Here it is better to give it back. Not used in the voice engine,
/// which does ask for and free big blocks all the time.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn adjust() {
    unsafe extern "C" {
        fn mallopt(setting: i32, value: i32) -> i32;
    }
    const M_MMAP_THRESHOLD: i32 = -3;
    const M_ARENA_MAX: i32 = -8;
    unsafe {
        mallopt(M_MMAP_THRESHOLD, 128 * 1024);
        mallopt(M_ARENA_MAX, 1);
    }
}

/// Gives back to the system the holes left by freeing thousands of small things at once.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn give_back() {
    unsafe extern "C" {
        fn malloc_trim(margin: usize) -> i32;
    }
    unsafe { malloc_trim(0) };
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn adjust() {}
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn give_back() {}

pub fn measure() -> Option<(u64, u64)> {
    read(std::process::id())
}

/// Resident memory of another process.
pub fn measure_process(id: u32) -> Option<u64> {
    read(id).map(|(_, resident)| resident)
}

/// Private memory of the programs a process opened, and of those they opened.
#[cfg(windows)]
pub fn measure_opened_by(id: u32) -> u64 {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut every = vec![];
    // SAFETY: Windows fills in one entry at a time, and the snapshot is closed here.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return 0 };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more.is_ok() {
            every.push((entry.th32ProcessID, entry.th32ParentProcessID));
            more = Process32NextW(snapshot, &mut entry);
        }
        _ = CloseHandle(snapshot);
    }
    let (mut family, mut seen) = (vec![id], 0);
    while let Some(&parent) = family.get(seen) {
        let children: Vec<u32> = every.iter().filter(|(child, of)| *of == parent && !family.contains(child)).map(|(child, _)| *child).collect();
        family.extend(children);
        seen += 1;
    }
    family.iter().filter_map(|&p| read(p)).map(|(private, _)| private).sum()
}

#[cfg(windows)]
fn read(id: u32) -> Option<(u64, u64)> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut m = PROCESS_MEMORY_COUNTERS::default();
    let size = size_of_val(&m) as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        // If it fails, the counters stay at zero.
        _ = GetProcessMemoryInfo(process, &mut m, size);
        _ = CloseHandle(process);
    }
    (m.WorkingSetSize > 0).then_some((m.PagefileUsage as u64 >> 20, m.WorkingSetSize as u64 >> 20))
}

#[cfg(not(windows))]
fn read(id: u32) -> Option<(u64, u64)> {
    let state = std::fs::read_to_string(format!("/proc/{id}/status")).ok()?;
    let field = |name: &str| -> Option<u64> {
        let line = state.lines().find(|l| l.starts_with(name))?;
        line.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kb| kb.div_ceil(1024))
    };
    Some((field("RssAnon:")?, field("VmRSS:")?))
}
