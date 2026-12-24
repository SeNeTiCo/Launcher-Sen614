use rustix::fs::{Mode, OFlags, openat};
use std::{
    fs::{self, File},
    io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Component, Path},
};

fn check_directory(directory: &File, owner: u32, final_parent: bool) -> io::Result<()> {
    let metadata = directory.metadata()?;
    let mode = metadata.permissions().mode();
    let trusted_sticky_root = metadata.uid() == 0 && mode & 0o1000 != 0 && !final_parent;
    if (metadata.uid() != owner && metadata.uid() != 0)
        || (final_parent && metadata.uid() != owner)
        || (mode & 0o022 != 0 && !trusted_sticky_root)
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Diretório de log com proprietário ou permissões inseguros",
        ));
    }
    Ok(())
}

/// Open relative to verified directory descriptors. Never truncate or chmod an
/// existing target before checking its type, owner and hard-link count.
pub(crate) fn open(path: &Path, truncate: bool) -> io::Result<File> {
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Nome de arquivo de log inválido",
        )
    })?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = std::path::absolute(parent)?;
    let owner = rustix::process::geteuid().as_raw();
    let directory_flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut directory = File::from(rustix::fs::open("/", directory_flags, Mode::empty())?);
    check_directory(&directory, owner, false)?;
    for component in parent.components() {
        let name = match component {
            Component::RootDir | Component::CurDir => continue,
            Component::Normal(name) => name,
            Component::ParentDir => std::ffi::OsStr::new(".."),
            Component::Prefix(_) => return Err(io::Error::from(io::ErrorKind::InvalidInput)),
        };
        directory = File::from(openat(&directory, name, directory_flags, Mode::empty())?);
        check_directory(&directory, owner, false)?;
    }
    check_directory(&directory, owner, true)?;
    let mut flags =
        OFlags::WRONLY | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
    if !truncate {
        flags |= OFlags::APPEND;
    }
    let descriptor = openat(&directory, name, flags, Mode::RUSR | Mode::WUSR).map_err(|error| {
        if error == rustix::io::Errno::LOOP {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Arquivo de log não pode ser um link simbólico",
            )
        } else {
            io::Error::from(error)
        }
    })?;
    let file = File::from(descriptor);
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.uid() != owner
        || metadata.nlink() != 1
        || metadata.permissions().mode() & 0o022 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "O arquivo de log tem tipo, proprietário, permissões ou links inseguros",
        ));
    }
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    if truncate {
        file.set_len(0)?;
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, os::unix::fs::symlink};

    #[test]
    fn symlinks_and_hard_links_are_rejected_before_touching_the_target() {
        let temporary = crate::test_support::temporary();
        let victim = temporary.0.join("document.txt");
        fs::write(&victim, "preserved document").unwrap();
        fs::set_permissions(&victim, fs::Permissions::from_mode(0o644)).unwrap();
        let symbolic = temporary.0.join("symbolic.log");
        let hard = temporary.0.join("hard.log");
        symlink(&victim, &symbolic).unwrap();
        fs::hard_link(&victim, &hard).unwrap();
        for path in [&symbolic, &hard] {
            for truncate in [false, true] {
                assert!(open(path, truncate).is_err());
                assert_eq!(fs::read_to_string(&victim).unwrap(), "preserved document");
                assert_eq!(
                    victim.metadata().unwrap().permissions().mode() & 0o777,
                    0o644
                );
            }
        }
    }

    #[test]
    fn linked_or_shared_directories_are_rejected_and_regular_logs_still_work() {
        let temporary = crate::test_support::temporary();
        let directory = temporary.0.join("logs");
        fs::create_dir(&directory).unwrap();
        let linked = temporary.0.join("linked");
        symlink(&directory, &linked).unwrap();
        assert!(open(&linked.join("output.log"), false).is_err());
        assert!(!directory.join("output.log").exists());
        for permissions in [0o775, 0o777] {
            fs::set_permissions(&directory, fs::Permissions::from_mode(permissions)).unwrap();
            assert!(open(&directory.join("output.log"), false).is_err());
            assert!(!directory.join("output.log").exists());
        }
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let path = directory.join("output.log");
        fs::write(&path, "preserved").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
        assert!(open(&path, true).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "preserved");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        open(&path, true).unwrap();
        open(&path, false).unwrap().write_all(b"first").unwrap();
        open(&path, false).unwrap().write_all(b" second").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "first second");
        open(&path, true)
            .unwrap()
            .write_all(b"replacement")
            .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "replacement");
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }
}
