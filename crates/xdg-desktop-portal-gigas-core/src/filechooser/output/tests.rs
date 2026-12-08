use super::*;

#[test]
fn empty_or_blank_output_returns_empty_vec() {
    assert!(
        parse_chooser_output(b"", ChooserMode::Open, false)
            .expect("empty")
            .is_empty()
    );
    assert!(
        parse_chooser_output(b"\n\r\n\n", ChooserMode::Save, false)
            .expect("blank lines")
            .is_empty()
    );
}

#[test]
fn parses_single_and_multiple_absolute_paths_including_crlf() {
    let paths = parse_chooser_output(
        b"/home/gigas/one.txt\r\n\n/home/gigas/two words.txt\n",
        ChooserMode::Open,
        true,
    )
    .expect("multiple paths");

    assert_eq!(
        paths,
        vec![
            PathBuf::from("/home/gigas/one.txt"),
            PathBuf::from("/home/gigas/two words.txt"),
        ]
    );
}

#[test]
fn rejects_multiple_paths_when_not_allowed() {
    let data = b"/tmp/a\n/tmp/b\n";
    assert!(matches!(
        parse_chooser_output(data, ChooserMode::Open, false),
        Err(CoreError::InvalidSelection { .. })
    ));
    assert!(matches!(
        parse_chooser_output(data, ChooserMode::Save, true),
        Err(CoreError::InvalidSelection { .. })
    ));
    assert!(matches!(
        parse_chooser_output(data, ChooserMode::SaveFiles, true),
        Err(CoreError::InvalidSelection { .. })
    ));
}

#[test]
fn rejects_relative_path_and_nul_byte_with_line_numbers() {
    assert_eq!(
        parse_chooser_output(b"/ok\nrelative/file\n", ChooserMode::Open, true),
        Err(CoreError::InvalidOutputLine {
            line: 2,
            reason: "path must be absolute (start with '/')".into(),
        })
    );
    assert_eq!(
        parse_chooser_output(b"/bad\0path\n", ChooserMode::Open, false),
        Err(CoreError::InvalidOutputLine {
            line: 1,
            reason: "path must not contain NUL bytes".into(),
        })
    );
}
