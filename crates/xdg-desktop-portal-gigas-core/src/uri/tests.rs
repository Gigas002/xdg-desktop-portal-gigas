use super::*;

#[test]
fn encodes_and_decodes_ascii_spaces_and_special_chars() {
    let raw = b"/home/gigas/My Files/100% #1? (draft).txt";
    let uri = encode_file_uri(raw).expect("valid path");
    assert_eq!(
        uri,
        "file:///home/gigas/My%20Files/100%25%20%231%3F%20%28draft%29.txt"
    );
    let roundtrip = decode_file_uri(&uri).expect("valid uri");
    assert_eq!(roundtrip, raw);
}

#[test]
fn encodes_and_decodes_utf8_and_non_utf8_bytes() {
    let utf8 = "/tmp/привет/日本語.rs".as_bytes();
    let uri = encode_file_uri(utf8).expect("valid utf8 path");
    assert!(uri.starts_with("file:///tmp/"));
    assert_eq!(decode_file_uri(&uri).expect("decode utf8"), utf8);

    let non_utf8 = b"/tmp/raw-\xff-\xfe.bin";
    let uri = encode_file_uri(non_utf8).expect("valid raw unix path");
    assert_eq!(uri, "file:///tmp/raw-%FF-%FE.bin");
    assert_eq!(decode_file_uri(&uri).expect("decode raw"), non_utf8);
}

#[test]
fn decodes_localhost_and_lowercase_hex() {
    let decoded = decode_file_uri("file://localhost/tmp/a%20b%2fc").expect("valid localhost uri");
    assert_eq!(decoded, b"/tmp/a b/c");
}

#[test]
fn encode_rejects_empty_relative_and_nul() {
    assert!(matches!(
        encode_file_uri(b""),
        Err(CoreError::InvalidPath { .. })
    ));
    assert!(matches!(
        encode_file_uri(b"relative/path.txt"),
        Err(CoreError::InvalidPath { .. })
    ));
    assert!(matches!(
        encode_file_uri(b"/tmp/bad\0name"),
        Err(CoreError::InvalidPath { .. })
    ));
}

#[test]
fn decode_rejects_invalid_uris() {
    for bad in [
        "https://example.com/file",
        "file://remote-host/tmp/a",
        "file:///tmp/truncated%",
        "file:///tmp/truncated%2",
        "file:///tmp/bad%ZZhex",
        "file:///tmp/nul%00byte",
        "file:///tmp/raw\0nul",
    ] {
        assert!(
            matches!(decode_file_uri(bad), Err(CoreError::InvalidUri { .. })),
            "expected error for {bad:?}"
        );
    }
}

#[test]
fn decode_dbus_c_bytes_strips_trailing_nuls_and_rejects_interior_nuls() {
    assert_eq!(
        decode_dbus_c_bytes(b"/home/gigas\0").expect("single trailing nul"),
        b"/home/gigas"
    );
    assert_eq!(
        decode_dbus_c_bytes(b"/home/gigas\0\0").expect("multiple trailing nuls"),
        b"/home/gigas"
    );
    assert_eq!(
        decode_dbus_c_bytes(b"/home/gigas").expect("without nul"),
        b"/home/gigas"
    );
    assert!(matches!(
        decode_dbus_c_bytes(b"\0"),
        Err(CoreError::InvalidPath { .. })
    ));
    assert!(matches!(
        decode_dbus_c_bytes(b"/home\0/gigas\0"),
        Err(CoreError::InvalidPath { .. })
    ));
}
