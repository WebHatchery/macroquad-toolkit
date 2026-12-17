pub(super) struct Host {
    pub disabled: bool,
    pub source: &'static str,
}

#[cfg(target_arch = "wasm32")]
pub(super) fn host() -> Host {
    extern "C" {
        fn analytics_host_flags() -> u32;
    }
    let flags = unsafe { analytics_host_flags() };
    Host {
        disabled: flags & 2 != 0,
        source: if flags & 4 != 0 {
            "itch"
        } else {
            "webhatchery"
        },
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn host() -> Host {
    Host {
        disabled: false,
        source: "webhatchery",
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) fn foreground() -> bool {
    extern "C" {
        fn analytics_foreground() -> bool;
    }
    unsafe { analytics_foreground() }
}

#[cfg(target_os = "windows")]
pub(super) fn foreground() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
        fn GetWindowThreadProcessId(window: *mut std::ffi::c_void, process: *mut u32) -> u32;
    }
    let mut foreground_process = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut foreground_process);
    }
    foreground_process == std::process::id()
}

#[cfg(not(any(target_arch = "wasm32", target_os = "windows")))]
pub(super) fn foreground() -> bool {
    true
}
