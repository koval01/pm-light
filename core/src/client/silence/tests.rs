use super::*;

#[test]
fn only_the_direct_way_is_looked_at() {
    let base = "https://mail-api.proton.me/api";
    assert_eq!(host_of(false, base), Some(("mail-api.proton.me".to_string(), 443)));
    assert_eq!(host_of(true, base), None, "a look went around Tor");
    assert_eq!(host_of(false, "http://127.0.0.1:1"), None);
    assert_eq!(host_of(false, "nonsense"), None);
}
