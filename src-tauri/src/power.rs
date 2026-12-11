#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU32, Ordering};

    type IONotificationPortRef = *mut c_void;
    type CFRunLoopSourceRef = *mut c_void;
    type CFRunLoopRef = *mut c_void;
    pub type CFStringRef = *const c_void;
    type PowerCallback = extern "C" fn(*mut c_void, u32, u32, *mut c_void);

    const CAN_SLEEP: u32 = 0xE000_0270;
    const WILL_SLEEP: u32 = 0xE000_0280;
    const POWERED_ON: u32 = 0xE000_0300;

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IORegisterForSystemPower(refcon: *mut c_void, port: *mut IONotificationPortRef, cb: PowerCallback, notifier: *mut u32) -> u32;
        fn IONotificationPortGetRunLoopSource(port: IONotificationPortRef) -> CFRunLoopSourceRef;
        fn IOAllowPowerChange(kernel_port: u32, notification_id: isize) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopCommonModes: CFStringRef;
        fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
        fn CFRunLoopRun();
    }

    static ROOT: AtomicU32 = AtomicU32::new(0);

    extern "C" fn on_power(_refcon: *mut c_void, _service: u32, msg: u32, arg: *mut c_void) {
        let allow = || unsafe {
            IOAllowPowerChange(ROOT.load(Ordering::SeqCst), arg as isize);
        };
        match msg {
            CAN_SLEEP => allow(),
            WILL_SLEEP => {
                if let Some(e) = crate::pro::get() {
                    tauri::async_runtime::block_on(e.materialize_before_sleep());
                }
                allow();
            }
            POWERED_ON => tracing::info!("Mac aufgewacht"),
            _ => {}
        }
    }

    pub fn watch_sleep() {
        let spawned = std::thread::Builder::new().name("ltx-power".into()).spawn(|| unsafe {
            let mut port: IONotificationPortRef = std::ptr::null_mut();
            let mut notifier: u32 = 0;
            let root = IORegisterForSystemPower(std::ptr::null_mut(), &mut port, on_power, &mut notifier);
            if root == 0 || port.is_null() {
                tracing::warn!("Ruhezustands-Meldungen nicht verfügbar");
                return;
            }
            ROOT.store(root, Ordering::SeqCst);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), IONotificationPortGetRunLoopSource(port), kCFRunLoopCommonModes);
            CFRunLoopRun();
        });
        if let Err(e) = spawned {
            tracing::warn!(%e, "Power-Thread nicht gestartet");
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::watch_sleep;

#[cfg(not(target_os = "macos"))]
pub fn watch_sleep() {}
