use super::{LockdownConfig, LockdownSwitches};

#[test]
fn the_default_is_enabled_and_locks_nothing() {
    let cfg = LockdownConfig::default();
    assert!(cfg.enabled);
    assert_eq!(cfg.switches, LockdownSwitches::default());
}
