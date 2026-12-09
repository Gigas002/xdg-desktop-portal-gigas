use super::*;

#[test]
fn formats_inhibit_flags_and_builds_invocation() {
    let flags = InhibitFlags::from_bits_truncate(InhibitFlags::SUSPEND | InhibitFlags::IDLE | 0xF0);
    assert_eq!(flags.bits(), 12);
    assert_eq!(flags.as_csv(), "suspend,idle");

    let inv = build_inhibit_invocation(
        PathBuf::from("/bin/inhibit.sh"),
        &InhibitRequest {
            app_id: "firefox".into(),
            flags,
            reason: Some("Playing video".into()),
        },
        false,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(inv.env.get("XDP_GIGAS_FLAGS").unwrap(), "suspend,idle");
    assert_eq!(inv.env.get("XDP_GIGAS_REASON").unwrap(), "Playing video");
}
