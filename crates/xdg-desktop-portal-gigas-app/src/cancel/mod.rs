//! Cooperative and immediate-callback cancellation token for portal requests.

use std::fmt;
use std::sync::{Arc, Mutex};

struct CancelState {
    cancelled: bool,
    listeners: Vec<Box<dyn FnOnce() + Send>>,
}

/// Thread-safe cancellation token shared between a portal request and its D-Bus `Request.Close`
/// handle.
#[derive(Clone)]
pub struct CancelToken {
    inner: Arc<Mutex<CancelState>>,
}

impl fmt::Debug for CancelToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CancelToken")
            .field("cancelled", &self.is_cancelled())
            .finish()
    }
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancelToken {
    /// Creates an active, uncancelled token.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CancelState {
                cancelled: false,
                listeners: Vec::new(),
            })),
        }
    }

    /// Returns `true` once [`CancelToken::cancel`] has been called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.cancelled
    }

    /// Marks the token cancelled and invokes all registered callbacks immediately.
    ///
    /// Subsequent calls are no-ops.
    pub fn cancel(&self) {
        let listeners = {
            let mut guard = self
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard.cancelled {
                return;
            }
            guard.cancelled = true;
            std::mem::take(&mut guard.listeners)
        };

        for listener in listeners {
            listener();
        }
    }

    /// Registers a callback invoked when the token is cancelled.
    ///
    /// If the token is already cancelled, `callback` is invoked synchronously right away.
    pub fn on_cancel<F>(&self, callback: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let already_cancelled = {
            let mut guard = self
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard.cancelled {
                true
            } else {
                guard.listeners.push(Box::new(callback));
                return;
            }
        };

        if already_cancelled {
            callback();
        }
    }
}

#[cfg(test)]
mod tests;
