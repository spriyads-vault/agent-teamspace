//! Keeps the API guide honest: every address the server answers is in it.
#![allow(clippy::unwrap_used)]

#[test]
fn every_address_is_in_the_api_guide() {
    let guide = include_str!("../../../docs/api.md");
    let mut missing = Vec::new();
    for code in [include_str!("../src/api.rs"), include_str!("../src/company.rs")] {
        let routes = code.split(".route(\"").skip(1);
        missing.extend(routes.map(|r| r.split('"').next().unwrap()).filter(|p| !guide.contains(&format!("/api{p}`"))));
    }
    assert!(missing.is_empty(), "docs/api.md does not mention {missing:?}");
}
