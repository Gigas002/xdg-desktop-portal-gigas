use super::*;

#[test]
fn error_messages_include_their_inputs() {
    let uri = CoreError::InvalidUri {
        input: "http://example.com".into(),
        reason: "expected file:// scheme".into(),
    };
    assert!(uri.to_string().contains("http://example.com"));
    assert!(uri.to_string().contains("expected file:// scheme"));

    let path = CoreError::InvalidPath {
        path: "relative/file".into(),
        reason: "path must be absolute".into(),
    };
    assert!(path.to_string().contains("relative/file"));

    let handle = CoreError::InvalidRequestHandle {
        handle: "bad/handle".into(),
        reason: "must start with '/'".into(),
    };
    assert!(handle.to_string().contains("bad/handle"));

    let line = CoreError::InvalidOutputLine {
        line: 3,
        reason: "contains NUL byte".into(),
    };
    assert!(line.to_string().contains("line 3"));

    let many = CoreError::TooManyFiles {
        count: 5000,
        max: 4096,
    };
    assert!(many.to_string().contains("5000"));
    assert!(many.to_string().contains("4096"));
}
