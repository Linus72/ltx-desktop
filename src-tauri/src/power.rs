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
        fn IOPMAssertionCreateWithName(kind: CFStringRef, level: u32, name: CFStringRef, id: *mut u32) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopCommonModes: CFStringRef;
        fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
        fn CFRunLoopRun();
        fn CFStringCreateWithCString(alloc: *const c_void, s: *const std::ffi::c_char, encoding: u32) -> CFStringRef;
        fn CFRelease(cf: *const c_void);
    }

    static ROOT: AtomicU32 = AtomicU32::new(0);
    static ASSERTION: AtomicU32 = AtomicU32::new(0);
    const UTF8: u32 = 0x0800_0100;
    const ASSERTION_ON: u32 = 255;

    fn cf(s: &str) -> CFStringRef {
        let c = std::ffi::CString::new(s).unwrap_or_default();
        unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), UTF8) }
    }

    pub fn keep_awake(on: bool) -> bool {
        let cur = ASSERTION.load(Ordering::SeqCst);
        if on == (cur != 0) {
            return on;
        }
        if !on {
            unsafe { IOPMAssertionRelease(cur) };
            ASSERTION.store(0, Ordering::SeqCst);
            tracing::info!("Wachhalten beendet");
            return false;
        }
        let kind = cf("PreventUserIdleSystemSleep");
        let name = cf(crate::i18n::text("LTX schützt offene Positionen"));
        let mut id: u32 = 0;
        let rc = unsafe { IOPMAssertionCreateWithName(kind, ASSERTION_ON, name, &mut id) };
        unsafe {
            CFRelease(kind);
            CFRelease(name);
        }
        if rc != 0 || id == 0 {
            tracing::warn!(rc, "Power Assertion nicht erstellt");
            return false;
        }
        ASSERTION.store(id, Ordering::SeqCst);
        tracing::info!("Wachhalten aktiv");
        true
    }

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
pub use mac::{keep_awake, watch_sleep};

#[cfg(not(target_os = "macos"))]
pub fn watch_sleep() {}

#[cfg(not(target_os = "macos"))]
pub fn keep_awake(_on: bool) -> bool {
    false
}
