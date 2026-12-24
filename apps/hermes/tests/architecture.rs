const HERMES_MANIFEST: &str = include_str!("../Cargo.toml");
const CORE_MANIFEST: &str = include_str!("../../../crates/sen614-core/Cargo.toml");
const UI_KIT_MANIFEST: &str = include_str!("../../../crates/sen614-ui-kit/Cargo.toml");
const FUSION_MANIFEST: &str = include_str!("../../fusion/Cargo.toml");

#[test]
fn crate_boundaries_keep_core_independent_from_apps() {
    assert!(HERMES_MANIFEST.contains("sen614-core.workspace = true"));
    assert!(HERMES_MANIFEST.contains("sen614-ui-kit.workspace = true"));
    assert!(!HERMES_MANIFEST.contains("sen614-fusion"));

    assert!(!CORE_MANIFEST.contains("victory-xmem-launcher"));
    assert!(!CORE_MANIFEST.contains("sen614-fusion"));
    assert!(!CORE_MANIFEST.contains("iced"));
    assert!(!CORE_MANIFEST.contains("path = \"../../apps"));

    assert!(!UI_KIT_MANIFEST.contains("sen614-core"));
    assert!(!UI_KIT_MANIFEST.contains("victory-xmem-launcher"));
    assert!(!UI_KIT_MANIFEST.contains("sen614-fusion"));

    assert!(FUSION_MANIFEST.contains("sen614-core.workspace = true"));
    assert!(FUSION_MANIFEST.contains("sen614-ui-kit.workspace = true"));
    assert!(!FUSION_MANIFEST.contains("victory-xmem-launcher"));
    assert!(!FUSION_MANIFEST.contains("apps/hermes"));
}
