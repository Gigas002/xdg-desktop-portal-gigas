use xdg_desktop_portal_gigas_app::CancelToken;

use super::ActiveScripts;

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime")
}

#[test]
fn shutdown_cancels_every_running_script_and_returns_once_all_are_removed() {
    let active = ActiveScripts::new();
    let first = CancelToken::new();
    let second = CancelToken::new();
    let first_id = active.insert(first.clone());
    let second_id = active.insert(second.clone());
    active.remove(first_id);
    assert!(
        !first.is_cancelled(),
        "removing a script does not cancel it"
    );
    // The second script's task removes it once it sees the cancel.
    let waiter = std::sync::Arc::new(active);
    let remover = std::sync::Arc::clone(&waiter);
    runtime().block_on(async move {
        let wait = tokio::spawn(async move { waiter.cancel_and_wait().await });
        while !second.is_cancelled() {
            tokio::task::yield_now().await;
        }
        remover.remove(second_id);
        wait.await.expect("cancel_and_wait returns");
    });
}

#[test]
fn a_script_registered_during_shutdown_is_cancelled_at_once() {
    let active = ActiveScripts::new();
    runtime().block_on(active.cancel_and_wait());
    let late = CancelToken::new();
    let id = active.insert(late.clone());
    assert!(late.is_cancelled());
    active.remove(id);
}

#[test]
fn shutdown_with_nothing_running_returns_at_once() {
    runtime().block_on(ActiveScripts::new().cancel_and_wait());
}
