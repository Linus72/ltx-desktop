use crate::error::{AppError, Result};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::msg_send;
use objc2_foundation::NSString;
use std::sync::mpsc;
use std::time::Duration;

#[link(name = "LocalAuthentication", kind = "framework")]
extern "C" {}

const POLICY_DEVICE_OWNER: isize = 2;

static GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn describe(err: *mut AnyObject) -> String {
    if err.is_null() {
        return String::new();
    }
    let d: Option<Retained<NSString>> = unsafe { msg_send![&*err, localizedDescription] };
    d.map(|s| s.to_string()).unwrap_or_default()
}

fn evaluate(reason: &str) -> std::result::Result<(), String> {
    let cls = AnyClass::get(c"LAContext").ok_or_else(|| crate::tr!("LocalAuthentication nicht verfügbar"))?;
    let ctx: Retained<AnyObject> = unsafe { msg_send![cls, new] };
    let mut err: *mut AnyObject = std::ptr::null_mut();
    let can: Bool = unsafe { msg_send![&*ctx, canEvaluatePolicy: POLICY_DEVICE_OWNER, error: &mut err] };
    if !can.as_bool() {
        return Err(crate::tr!("Touch ID und Gerätepasswort nicht verfügbar. {}", describe(err)));
    }
    let (tx, rx) = mpsc::channel::<std::result::Result<(), String>>();
    let block = RcBlock::new(move |ok: Bool, e: *mut AnyObject| {
        let _ = tx.send(if ok.as_bool() { Ok(()) } else { Err(describe(e)) });
    });
    let text = NSString::from_str(reason);
    unsafe {
        let _: () = msg_send![&*ctx, evaluatePolicy: POLICY_DEVICE_OWNER, localizedReason: &*text, reply: &*block];
    }
    let res = rx.recv_timeout(Duration::from_secs(180)).unwrap_or_else(|_| Err(crate::tr!("Zeit abgelaufen")));
    drop(ctx);
    res
}

pub async fn verify(reason: &str) -> Result<()> {
    let _gate = GATE.lock().await;
    let reason = reason.to_string();
    let res = tokio::task::spawn_blocking(move || evaluate(&reason)).await.map_err(|e| AppError::Other(e.to_string()))?;
    res.map_err(|e| {
        tracing::info!("Touch ID abgelehnt");
        AppError::NotPermitted(if e.is_empty() { crate::tr!("Touch ID nicht bestätigt") } else { crate::tr!("Touch ID nicht bestätigt: {}", e) })
    })
}
