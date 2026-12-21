//! Когда запускать фоновую синхронизацию. Чистая логика без часов и потоков.

use std::time::{Duration, Instant};

/// Периодический запуск, если ничего не менялось.
pub(crate) const PERIOD: Duration = Duration::from_secs(60);
/// Пауза после последнего изменения базы перед запуском.
pub(crate) const DEBOUNCE: Duration = Duration::from_secs(3);

/// Решает, пора ли синхронизироваться.
///
/// Следит за `PRAGMA data_version` через то же соединение, которым пишет синхронизация: свои
/// записи (в том числе `last_sync`) этим соединением не видны, поэтому цикл «изменение →
/// синхронизация → изменение» невозможен.
#[derive(Debug)]
pub(crate) struct Scheduler {
    version: Option<i64>,
    changed_at: Option<Instant>,
    last_run: Instant,
}

impl Scheduler {
    pub(crate) fn new(now: Instant, version: Option<i64>) -> Self {
        Self {
            version,
            changed_at: None,
            last_run: now,
        }
    }

    /// Вызывается раз в секунду. `true` — пора запускать синхронизацию.
    pub(crate) fn tick(&mut self, now: Instant, version: Option<i64>) -> bool {
        if let Some(seen) = version
            && self.version != Some(seen)
        {
            self.version = Some(seen);
            self.changed_at = Some(now);
        }
        let settled = self
            .changed_at
            .is_some_and(|at| now.duration_since(at) >= DEBOUNCE);
        settled || now.duration_since(self.last_run) >= PERIOD
    }

    /// Синхронизация (любая) завершилась.
    pub(crate) fn ran(&mut self, now: Instant) {
        self.changed_at = None;
        self.last_run = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(base: Instant, n: u64) -> Instant {
        base + Duration::from_secs(n)
    }

    #[test]
    fn quiet_base_waits_for_period() {
        let t0 = Instant::now();
        let mut s = Scheduler::new(t0, Some(1));
        assert!(!s.tick(secs(t0, 1), Some(1)));
        assert!(!s.tick(secs(t0, 59), Some(1)));
        assert!(s.tick(secs(t0, 60), Some(1)));
    }

    #[test]
    fn change_runs_after_debounce() {
        let t0 = Instant::now();
        let mut s = Scheduler::new(t0, Some(1));
        assert!(!s.tick(secs(t0, 5), Some(2)));
        assert!(!s.tick(secs(t0, 7), Some(2)));
        assert!(s.tick(secs(t0, 8), Some(2)));
    }

    #[test]
    fn new_change_postpones_run() {
        let t0 = Instant::now();
        let mut s = Scheduler::new(t0, Some(1));
        assert!(!s.tick(secs(t0, 5), Some(2)));
        assert!(!s.tick(secs(t0, 7), Some(3)));
        assert!(!s.tick(secs(t0, 9), Some(3)));
        assert!(s.tick(secs(t0, 10), Some(3)));
    }

    #[test]
    fn own_writes_do_not_retrigger() {
        let t0 = Instant::now();
        let mut s = Scheduler::new(t0, Some(1));
        assert!(s.tick(secs(t0, 60), Some(1)));
        s.ran(secs(t0, 60));
        // Версия через наше соединение не меняется от наших записей.
        assert!(!s.tick(secs(t0, 61), Some(1)));
        assert!(!s.tick(secs(t0, 100), Some(1)));
        assert!(s.tick(secs(t0, 120), Some(1)));
    }

    #[test]
    fn unreadable_version_is_ignored() {
        let t0 = Instant::now();
        let mut s = Scheduler::new(t0, Some(1));
        assert!(!s.tick(secs(t0, 10), None));
    }
}
