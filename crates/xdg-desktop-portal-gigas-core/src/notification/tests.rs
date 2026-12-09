use super::*;

#[test]
fn builds_add_and_remove_notification_invocations() {
    let add = build_add_invocation(
        PathBuf::from("/bin/notification.sh"),
        &AddNotificationRequest {
            app_id: "org.example.App".into(),
            id: "msg-1".into(),
            title: "Hello".into(),
            body: "World".into(),
            priority: NotificationPriority::Urgent,
            icon: Some("dialog-information".into()),
            default_action: Some("app.open".into()),
        },
        true,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(add.env.get("XDP_GIGAS_MODE").unwrap(), "add");
    assert_eq!(add.env.get("XDP_GIGAS_PRIORITY").unwrap(), "urgent");
    assert_eq!(add.env.get("XDP_GIGAS_NOTIFICATION_ID").unwrap(), "msg-1");

    let rem = build_remove_invocation(
        PathBuf::from("/bin/notification.sh"),
        &RemoveNotificationRequest {
            app_id: "org.example.App".into(),
            id: "msg-1".into(),
        },
        false,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(rem.env.get("XDP_GIGAS_MODE").unwrap(), "remove");
    assert_eq!(rem.env.get("XDP_GIGAS_NOTIFICATION_ID").unwrap(), "msg-1");
}
