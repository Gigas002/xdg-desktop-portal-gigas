//! Scripts that run until their request or session ends, tracked for shutdown.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::Notify;
use xdg_desktop_portal_gigas_app::CancelToken;

/// Tracks the cancellation tokens of scripts that run until a request or session ends
/// (`Inhibit`, `ScreenCast`), so daemon shutdown (`SIGTERM`, `SIGINT`, or `NameLost`)
/// terminates every one of them immediately without leaking finished entries.
#[derive(Debug, Default)]
pub struct ActiveScripts {
    next_id: AtomicU64,
    active: Mutex<ActiveState>,
    drained: Notify,
}

#[derive(Debug, Default)]
struct ActiveState {
    shutting_down: bool,
    tokens: HashMap<u64, CancelToken>,
    running: usize,
}

impl ActiveScripts {
    /// Creates an empty tracker.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `cancel` and returns an ID for removal once the script finishes.
    ///
    /// If [`Self::cancel_and_wait`] was already invoked, cancels `cancel` immediately.
    pub fn insert(&self, cancel: CancelToken) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut guard = self
            .active
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.running += 1;
        if guard.shutting_down {
            drop(guard);
            cancel.cancel();
            return id;
        }
        guard.tokens.insert(id, cancel);
        id
    }

    /// Removes a finished entry so completed requests never accumulate in memory.
    pub fn remove(&self, id: u64) {
        let notify = {
            let mut guard = self
                .active
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.tokens.remove(&id);
            guard.running = guard.running.saturating_sub(1);
            guard.running == 0
        };
        if notify {
            self.drained.notify_waiters();
        }
    }

    /// Marks the daemon as shutting down, cancels every active script, and waits until all
    /// their tasks have terminated and reaped their child processes.
    pub async fn cancel_and_wait(&self) {
        let tokens: Vec<CancelToken> = {
            let mut guard = self
                .active
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.shutting_down = true;
            guard.tokens.drain().map(|(_, token)| token).collect()
        };
        for token in tokens {
            token.cancel();
        }

        loop {
            let notified = self.drained.notified();
            let remaining = {
                let guard = self
                    .active
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.running
            };
            if remaining == 0 {
                return;
            }
            notified.await;
        }
    }
}

#[cfg(test)]
mod tests;
