use xdg_desktop_portal_gigas_core::account::UserInformation;

use super::account_results;

#[test]
fn results_carry_id_name_and_an_image_only_when_set() {
    let info = UserInformation {
        id: "u".into(),
        name: "U Ser".into(),
        image: None,
    };
    let results = account_results(info.clone()).unwrap();
    assert_eq!(
        String::try_from(results["id"].try_clone().unwrap()).unwrap(),
        "u"
    );
    assert_eq!(
        String::try_from(results["name"].try_clone().unwrap()).unwrap(),
        "U Ser"
    );
    assert!(!results.contains_key("image"));
    let results = account_results(UserInformation {
        image: Some("file:///a.png".into()),
        ..info
    })
    .unwrap();
    assert_eq!(
        String::try_from(results["image"].try_clone().unwrap()).unwrap(),
        "file:///a.png"
    );
}
