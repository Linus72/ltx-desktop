use crate::types::AppEvent;
use parking_lot::Mutex;
use tauri::ipc::Channel;

#[derive(Default)]
pub struct Hub {
    subs: Mutex<Vec<Channel<AppEvent>>>,
}

impl Hub {
    pub fn replace(&self, ch: Channel<AppEvent>) {
        let mut subs = self.subs.lock();
        subs.clear();
        subs.push(ch);
    }

    pub fn emit(&self, ev: AppEvent) {
        let mut subs = self.subs.lock();
        subs.retain(|ch| ch.send(ev.clone()).is_ok());
    }
}
