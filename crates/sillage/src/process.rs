//! The memory of the running app as a whole.

/// Bytes of RAM only this app takes, as the Task Manager of Windows shows
/// them. `None` where that cannot be told.
pub fn used() -> Option<u64> {
    system::used()
}

/// Puts the memory of the app aside. Nothing is lost: the system keeps it at
/// hand for others and returns each part once it is touched again.
///
/// That takes a moment, so call it when nobody looks, not to make a number
/// small: letting go of what is not needed is what really helps. Does nothing
/// outside of Windows.
pub fn put_aside() {
    system::put_aside()
}

#[cfg(windows)]
mod system {
    /// `PROCESS_MEMORY_COUNTERS_EX2`. Older systems know it without the end.
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        size: u32,
        faults: u32,
        peak_in_ram: usize,
        in_ram: usize,
        pools: [usize; 4],
        committed: usize,
        peak_committed: usize,
        private: usize,
        private_in_ram: usize,
        shared_committed: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, size: u32) -> i32;
        fn K32EmptyWorkingSet(process: isize) -> i32;
    }

    pub fn used() -> Option<u64> {
        let whole = std::mem::size_of::<Counters>();
        let short = std::mem::offset_of!(Counters, private_in_ram);
        [whole, short].into_iter().find_map(|size| {
            let mut c = Counters { size: size as u32, ..Default::default() };
            // SAFETY: the buffer is at least `size` bytes, and the call writes no more.
            let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, size as u32) } != 0;
            ok.then_some(if size == whole { c.private_in_ram } else { c.in_ram } as u64)
        })
    }

    pub fn put_aside() {
        // SAFETY: the handle always means the running process.
        unsafe { K32EmptyWorkingSet(GetCurrentProcess()) };
    }
}

#[cfg(target_os = "linux")]
mod system {
    pub fn used() -> Option<u64> {
        let text = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = text.lines().find_map(|l| l.strip_prefix("RssAnon:"))?;
        let kb: u64 = line.trim().trim_end_matches("kB").trim().parse().ok()?;
        Some(kb * 1024)
    }
    pub fn put_aside() {}
}

#[cfg(not(any(windows, target_os = "linux")))]
mod system {
    pub fn used() -> Option<u64> {
        None
    }
    pub fn put_aside() {}
}
