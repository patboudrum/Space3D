//! Tests of `gltf_import`.

use super::*;

#[test]
fn buffer_uris_cannot_leave_the_folder() {
    let doc = Path::new("/models/a.gltf");
    assert_eq!(
        sibling(doc, "my%20data.bin").unwrap(),
        Path::new("/models/my data.bin")
    );
    for bad in [
        "../x.bin",
        "/etc/passwd",
        "sub/../../x",
        "C:/x.bin",
        "a\\b",
        "",
        "%zz",
    ] {
        assert!(sibling(doc, bad).is_err(), "{bad}");
    }
}
