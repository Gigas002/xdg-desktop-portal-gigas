use std::collections::BTreeMap;

use xdg_desktop_portal_gigas_core::background::AppState;

use super::app_state_vardict;

#[test]
fn app_states_become_u32_values() {
    let states = BTreeMap::from([
        ("firefox".to_owned(), AppState::Active),
        ("org.a".to_owned(), AppState::Background),
    ]);
    let vardict = app_state_vardict(states).unwrap();
    assert_eq!(
        u32::try_from(vardict["firefox"].try_clone().unwrap()),
        Ok(2)
    );
    assert_eq!(u32::try_from(vardict["org.a"].try_clone().unwrap()), Ok(0));
}
