const HERMES_MANIFEST: &str = include_str!("../Cargo.toml");
const CORE_MANIFEST: &str = include_str!("../../../crates/sen614-core/Cargo.toml");

#[test]
fn crate_boundaries_keep_core_independent_from_apps() {
    assert!(HERMES_MANIFEST.contains("sen614-core.workspace = true"));
    assert!(!HERMES_MANIFEST.contains("sen614-fusion"));

    assert!(!CORE_MANIFEST.contains("victory-xmem-launcher"));
    assert!(!CORE_MANIFEST.contains("sen614-fusion"));
    assert!(!CORE_MANIFEST.contains("iced"));
    assert!(!CORE_MANIFEST.contains("path = \"../../apps"));
}
