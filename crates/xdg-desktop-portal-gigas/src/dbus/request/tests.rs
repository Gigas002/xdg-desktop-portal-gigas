use super::*;

#[test]
fn request_interface_holds_shared_cancel_token() {
    let token = CancelToken::new();
    let iface = RequestInterface::new(token.clone());
    assert!(!token.is_cancelled());
    iface.cancel.cancel();
    assert!(token.is_cancelled());
}
