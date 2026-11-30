use parking_lot::Mutex;
use std::time::{Duration, Instant};

pub struct RateLimiter {
    inner: Mutex<Bucket>,
}

struct Bucket {
    capacity: f64,
    tokens: f64,
    per_sec: f64,
    last: Instant,
}

impl RateLimiter {
    pub fn new(per_minute: u32) -> Self {
        let cap = per_minute as f64;
        Self {
            inner: Mutex::new(Bucket { capacity: cap, tokens: cap, per_sec: cap / 60.0, last: Instant::now() }),
        }
    }

    pub async fn acquire(&self, weight: u32) {
        loop {
            let wait = {
                let mut b = self.inner.lock();
                let now = Instant::now();
                let dt = now.duration_since(b.last).as_secs_f64();
                b.tokens = (b.tokens + dt * b.per_sec).min(b.capacity);
                b.last = now;
                let w = weight as f64;
                if b.tokens >= w {
                    b.tokens -= w;
                    None
                } else {
                    Some(Duration::from_secs_f64((w - b.tokens) / b.per_sec))
                }
            };
            match wait {
                None => return,
                Some(d) => tokio::time::sleep(d.min(Duration::from_secs(5))).await,
            }
        }
    }
}
