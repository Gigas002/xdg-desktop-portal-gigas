use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[test]
fn cancel_notifies_registered_listeners_once() {
    let token = CancelToken::new();
    let clone = token.clone();
    let count = Arc::new(AtomicUsize::new(0));
    let c1 = Arc::clone(&count);
    let c2 = Arc::clone(&count);

    token.on_cancel(move || {
        c1.fetch_add(1, Ordering::SeqCst);
    });
    clone.on_cancel(move || {
        c2.fetch_add(1, Ordering::SeqCst);
    });

    assert!(!token.is_cancelled());
    token.cancel();
    assert!(clone.is_cancelled());
    assert_eq!(count.load(Ordering::SeqCst), 2);

    // Calling cancel again is a no-op.
    clone.cancel();
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn registering_after_cancel_invokes_immediately() {
    let token = CancelToken::new();
    token.cancel();

    let count = Arc::new(AtomicUsize::new(0));
    let c = Arc::clone(&count);
    token.on_cancel(move || {
        c.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
