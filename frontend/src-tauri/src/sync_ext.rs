//! Locks that keep working after a panic.
//!
//! A panicking task does not take the app down (see `[profile]` in the workspace
//! `Cargo.toml`), but it poisons the locks it held. With `lock().unwrap()` every later
//! command on that lock would panic too, including stopping and saving a recording. The
//! values guarded here are plain state (options, counters, handles), so using the last
//! value is safer than losing the meeting.

use std::sync::{Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub trait LockExt<T: ?Sized> {
    /// Locks, taking the value back if another thread panicked while holding it.
    fn lock_or_recover(&self) -> MutexGuard<'_, T>;
}

impl<T: ?Sized> LockExt<T> for Mutex<T> {
    fn lock_or_recover(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub trait RwLockExt<T: ?Sized> {
    fn read_or_recover(&self) -> RwLockReadGuard<'_, T>;
    fn write_or_recover(&self) -> RwLockWriteGuard<'_, T>;
}

impl<T: ?Sized> RwLockExt<T> for RwLock<T> {
    fn read_or_recover(&self) -> RwLockReadGuard<'_, T> {
        self.read().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write_or_recover(&self) -> RwLockWriteGuard<'_, T> {
        self.write().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_panic_while_holding_the_lock_does_not_block_the_next_user() {
        let state = Arc::new(Mutex::new(7));
        let held = state.clone();
        let _ = std::thread::spawn(move || {
            let mut guard = held.lock().unwrap();
            *guard = 8;
            panic!("expected by the test");
        })
        .join();
        assert!(state.is_poisoned());
        assert_eq!(*state.lock_or_recover(), 8);

        let shared = Arc::new(RwLock::new(1));
        let held = shared.clone();
        let _ = std::thread::spawn(move || {
            let _guard = held.write().unwrap();
            panic!("expected by the test");
        })
        .join();
        *shared.write_or_recover() = 2;
        assert_eq!(*shared.read_or_recover(), 2);
    }
}
