use sen614_core::{
    error::Result,
    services::packages::{self, DistroFamily, PackageCatalog},
};

/// Logical dependency groups needed by Fusion ports (old Xmem and larp-xmem).
/// Shared groups come from the core base catalogs; Fusion owns the extras.
pub const FUSION_PACKAGE_KEYS: &[&str] = &[
    "base",
    "git",
    "curl",
    "archive",
    "build_tools",
    "python",
    "glslang",
    "vulkan",
    "x11_dev",
    "wayland_dev",
    "pipewire_dev",
    "x11_extras",
    "audio_dev",
    "fontconfig_dev",
    "radv_driver",
    "xmem_build",
    "larpcity_runtime",
];

pub fn extra_catalog(family: DistroFamily) -> &'static str {
    match family {
        DistroFamily::Fedora => include_str!("../config/packages/fedora.toml"),
        DistroFamily::Debian => include_str!("../config/packages/debian.toml"),
        DistroFamily::Arch => include_str!("../config/packages/arch.toml"),
        DistroFamily::OpenSuse => include_str!("../config/packages/opensuse.toml"),
    }
}

pub fn catalog(family: DistroFamily) -> Result<PackageCatalog> {
    packages::catalog_with_extra(family, Some(extra_catalog(family)))
}

pub fn required_packages(family: DistroFamily) -> Result<Vec<String>> {
    catalog(family)?.expand(FUSION_PACKAGE_KEYS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const FAMILIES: [DistroFamily; 4] = [
        DistroFamily::Fedora,
        DistroFamily::Debian,
        DistroFamily::Arch,
        DistroFamily::OpenSuse,
    ];

    #[test]
    fn every_fusion_catalog_expands_all_required_groups() {
        for family in FAMILIES {
            let catalog = catalog(family).unwrap();
            let packages = required_packages(family).unwrap();
            assert!(!packages.is_empty(), "{family:?}");
            let allowlist = catalog.allowlist();
            assert!(
                packages.iter().all(|name| allowlist.contains(name)),
                "{family:?}"
            );
            assert!(packages.iter().any(|name| name == "bubblewrap"));
            assert!(packages.iter().any(|name| name == "bison"));
        }
    }

    #[test]
    fn every_fusion_catalog_has_well_formed_package_names() {
        for family in FAMILIES {
            let catalog = catalog(family).unwrap();
            let allowlist = catalog.allowlist();
            assert!(!allowlist.is_empty(), "{family:?}");
            assert_eq!(
                allowlist.len(),
                allowlist.iter().collect::<BTreeSet<_>>().len(),
                "{family:?}"
            );
            for name in allowlist {
                assert!(
                    !name.is_empty()
                        && name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || "+._-".contains(c)),
                    "{family:?}: {name}"
                );
            }
        }
    }
}
