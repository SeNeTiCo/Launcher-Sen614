use crate::error::{LauncherError, Result};
use quick_xml::{Reader, events::Event};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Component, Path, PathBuf},
};
#[derive(Debug, Clone)]
pub struct Game {
    pub directory: PathBuf,
    pub title_id: u32,
}
pub fn validate(directory: &Path) -> Result<Game> {
    let directory = fs::canonicalize(directory).map_err(|e| directory_error(directory, e))?;
    let text = directory
        .to_str()
        .ok_or_else(|| LauncherError::Validation("A pasta do jogo precisa ser UTF-8".into()))?;
    if text.chars().any(|c| c.is_control() || c == '\\') {
        return Err(LauncherError::Validation(
            "Caminho incompatível com o mapeamento Wine".into(),
        ));
    }
    let exe = find(&directory, "game_scarlett_master.exe")?;
    let shaders = find(&directory, "shaders.rpf")?;
    let manifest = find(&directory, "MicrosoftGame.config")?;
    if shaders
        .metadata()
        .map_err(|e| LauncherError::io(&shaders, e))?
        .len()
        == 0
    {
        return Err(LauncherError::Validation("shaders.rpf vazio".into()));
    }
    let mut file = File::open(&exe).map_err(|e| LauncherError::io(&exe, e))?;
    let mut header = [0u8; 64];
    file.read_exact(&mut header)
        .map_err(|e| LauncherError::io(&exe, e))?;
    if &header[..2] != b"MZ" {
        return Err(LauncherError::Validation(
            "Executável sem cabeçalho PE".into(),
        ));
    }
    let offset = u32::from_le_bytes(header[60..64].try_into().unwrap());
    file.seek(SeekFrom::Start(offset.into()))
        .map_err(|e| LauncherError::io(&exe, e))?;
    let mut pe = [0; 6];
    file.read_exact(&mut pe)
        .map_err(|e| LauncherError::io(&exe, e))?;
    if &pe[..4] != b"PE\0\0" || pe[4..] != [0x64, 0x86] {
        return Err(LauncherError::Validation(
            "Executável não é PE x86-64".into(),
        ));
    }
    let mut xml = String::new();
    File::open(&manifest)
        .map_err(|e| LauncherError::io(&manifest, e))?
        .take(131073)
        .read_to_string(&mut xml)
        .map_err(|e| LauncherError::io(&manifest, e))?;
    if xml.len() > 131072 {
        return Err(LauncherError::Validation(
            "Manifesto do jogo excede 128 KiB".into(),
        ));
    }
    let title_id = parse_title(&xml)?;
    Ok(Game {
        directory,
        title_id,
    })
}
fn directory_error(directory: &Path, error: io::Error) -> LauncherError {
    if error.kind() == io::ErrorKind::NotFound
        && let Some(volume) = removable_volume(directory)
        && matches!(volume.try_exists(), Ok(false))
    {
        return LauncherError::Validation(
            "A unidade da pasta do jogo está indisponível. O SSD pode estar bloqueado por senha, desmontado ou desconectado. Abra o disco no gerenciador de arquivos, desbloqueie-o se solicitado e tente novamente. Se a pasta mudou, selecione-a novamente.".into(),
        );
    }
    LauncherError::io(directory, error)
}

fn removable_volume(directory: &Path) -> Option<PathBuf> {
    let base = ["/run/media", "/media"]
        .into_iter()
        .map(Path::new)
        .find(|base| directory.starts_with(base))?;
    let mut components = directory.strip_prefix(base).ok()?.components();
    let (Some(Component::Normal(user)), Some(Component::Normal(volume))) =
        (components.next(), components.next())
    else {
        return None;
    };
    Some(base.join(user).join(volume))
}

fn find(dir: &Path, name: &str) -> Result<PathBuf> {
    let mut matches = Vec::new();
    for p in fs::read_dir(dir).map_err(|e| LauncherError::io(dir, e))? {
        let p = p.map_err(|e| LauncherError::io(dir, e))?;
        if p.file_name().to_string_lossy().eq_ignore_ascii_case(name) && p.path().is_file() {
            matches.push(p.path());
        }
    }
    if matches.len() != 1 {
        return Err(LauncherError::Validation(format!(
            "Arquivo ausente ou ambíguo: {name}"
        )));
    }
    Ok(matches.remove(0))
}
fn parse_title(xml: &str) -> Result<u32> {
    let mut reader = Reader::from_str(xml);
    let mut depth = 0;
    let mut roots = 0;
    let mut in_title = false;
    let mut title = String::new();
    let mut titles = 0;
    loop {
        match reader
            .read_event()
            .map_err(|e| LauncherError::Validation(format!("Manifesto XML inválido: {e}")))?
        {
            Event::Start(e) => {
                if depth == 0 {
                    roots += 1;
                    if roots != 1 || e.local_name().as_ref() != "Game" {
                        return Err(LauncherError::Validation(
                            "Raiz do manifesto deve ser Game".into(),
                        ));
                    }
                }
                depth += 1;
                if e.local_name().as_ref() == "TitleId" && depth == 2 {
                    titles += 1;
                    in_title = true;
                } else if in_title {
                    return Err(LauncherError::Validation(
                        "TitleId deve conter somente texto hexadecimal".into(),
                    ));
                }
            }
            Event::Empty(e) => {
                if depth == 0 {
                    return Err(LauncherError::Validation(
                        "Raiz vazia ou adicional no manifesto".into(),
                    ));
                }
                if in_title || (depth == 1 && e.local_name().as_ref() == "TitleId") {
                    return Err(LauncherError::Validation(
                        "TitleId vazio ou com elemento interno".into(),
                    ));
                }
            }
            Event::Text(e) if depth == 0 && !e.as_ref().trim().is_empty() => {
                return Err(LauncherError::Validation(
                    "Texto fora da raiz do manifesto".into(),
                ));
            }
            Event::CData(_) if in_title || depth == 0 => {
                return Err(LauncherError::Validation(
                    "CDATA não é aceito no TitleId ou fora da raiz".into(),
                ));
            }
            Event::End(_) => {
                if depth == 2 {
                    in_title = false;
                }
                depth -= 1;
            }
            Event::Text(e) if in_title => title.push_str(e.as_ref()),
            Event::DocType(_) => {
                return Err(LauncherError::Validation(
                    "DTD não é aceito no manifesto".into(),
                ));
            }
            Event::GeneralRef(_) if in_title => {
                return Err(LauncherError::Validation(
                    "TitleId deve ser hexadecimal literal".into(),
                ));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if depth != 0
        || roots != 1
        || titles != 1
        || title.trim().len() != 8
        || !title.trim().bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(LauncherError::Validation(
            "Manifesto incompleto ou TitleId inválido".into(),
        ));
    }
    let id = u32::from_str_radix(title.trim(), 16)
        .map_err(|_| LauncherError::Validation("TitleId inválido".into()))?;
    if id == 0 {
        return Err(LauncherError::Validation(
            "TitleId zero não é aceito".into(),
        ));
    }
    Ok(id)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_volume_explains_unlocking_and_other_io_errors_are_preserved() {
        let path = PathBuf::from(format!(
            "/run/media/launcher-test-{}/missing-volume/game",
            std::process::id()
        ));
        assert!(matches!(
            directory_error(&path, io::Error::from(io::ErrorKind::NotFound)),
            LauncherError::Validation(message) if message.contains("bloqueado por senha")
        ));
        assert!(matches!(
            directory_error(&path, io::Error::from(io::ErrorKind::PermissionDenied)),
            LauncherError::Io { .. }
        ));
        let temp = crate::test_support::temporary();
        assert!(matches!(
            validate(&temp.0.join("missing-game")),
            Err(LauncherError::Io { .. })
        ));
        assert_eq!(
            removable_volume(Path::new("/run/media/user/SSD/game")),
            Some(PathBuf::from("/run/media/user/SSD"))
        );
        assert!(removable_volume(Path::new("/home/user/game")).is_none());
    }

    #[test]
    fn manifest_requires_one_valid_title_and_no_entities() {
        assert_eq!(
            parse_title("<Game><TitleId>7952987A</TitleId></Game>").unwrap(),
            0x7952987A
        );
        for xml in [
            "<Game><TitleId>00000000</TitleId></Game>",
            "<Game><TitleId>7952987A</TitleId>",
            "<Game><TitleId>7952987A</TitleId></Game><Other/>",
            "text<Game><TitleId>7952987A</TitleId></Game>",
            "<Game><TitleId>7952987A<![CDATA[bad]]></TitleId></Game>",
            "<Game><TitleId>7952987A</TitleId><TitleId/></Game>",
            "<Game><TitleId>7952987A</TitleId><TitleId>7952987A</TitleId></Game>",
            "<!DOCTYPE Game [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><Game><TitleId>&x;</TitleId></Game>",
        ] {
            assert!(parse_title(xml).is_err());
        }
    }
}
