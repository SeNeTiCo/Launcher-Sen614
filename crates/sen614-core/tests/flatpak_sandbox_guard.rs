use std::{
    fs,
    path::{Path, PathBuf},
};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// Strips `#[cfg(test)]` modules at the end of a file so only production code
/// is inspected.
fn production_slice(source: &str) -> &str {
    source.split("#[cfg(test)]").next().unwrap_or(source)
}

#[test]
fn host_commands_never_share_file_with_sandbox_temp_dir() {
    let root = workspace_root();
    let mut files = Vec::new();
    for group in ["crates", "apps"] {
        let base = root.join(group);
        let Ok(entries) = fs::read_dir(&base) else {
            continue;
        };
        for entry in entries.flatten() {
            let src = entry.path().join("src");
            if src.is_dir() {
                collect_rs_files(&src, &mut files);
            }
        }
    }

    let mut violations = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).expect("read rust source");
        let prod = production_slice(&content);
        let uses_host_cmd = prod.contains("host::command(")
            || prod.contains("host::env_command(")
            || prod.contains("host::env_command_in(");
        if uses_host_cmd && prod.contains("std::env::temp_dir") {
            violations.push(format!(
                "{}: usa std::env::temp_dir() junto com host::command (use host::HostTempDir)",
                path.strip_prefix(&root).unwrap_or(&path).display()
            ));
        }
    }

    assert!(
        violations.is_empty(),
        "Violação de fronteira Flatpak/host detectada:\n{}",
        violations.join("\n")
    );
}

#[test]
fn production_code_does_not_probe_host_usr_libraries_directly() {
    let root = workspace_root();
    let mut files = Vec::new();
    for group in ["crates", "apps"] {
        let base = root.join(group);
        let Ok(entries) = fs::read_dir(&base) else {
            continue;
        };
        for entry in entries.flatten() {
            let src = entry.path().join("src");
            if src.is_dir() {
                collect_rs_files(&src, &mut files);
            }
        }
    }

    let mut violations = Vec::new();
    for path in files {
        let rel = path.strip_prefix(&root).unwrap_or(&path);
        if rel == Path::new("crates/sen614-core/src/services/host.rs") {
            continue;
        }
        let content = fs::read_to_string(&path).expect("read rust source");
        let prod = production_slice(&content);
        let mentions_usr_vulkan =
            prod.contains("/usr/share/vulkan") || prod.contains("/usr/lib64/libvulkan");
        if mentions_usr_vulkan && (prod.contains(".is_file()") || prod.contains("fs::copy(")) {
            let uses_host_lookup =
                prod.contains("host::find_host_file") && prod.contains("host::copy_from_host");
            let is_shell_probe = prod.contains("host::command(\"/usr/bin/sh\")");
            if !uses_host_lookup && !is_shell_probe {
                violations.push(format!(
                    "{}: acessa /usr/share/vulkan ou /usr/lib64 diretamente (use host::find_host_file e host::copy_from_host)",
                    rel.display()
                ));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Violação de leitura direta de /usr no sandbox detectada:\n{}",
        violations.join("\n")
    );
}
