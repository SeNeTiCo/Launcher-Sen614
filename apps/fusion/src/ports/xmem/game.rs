use std::path::{Path, PathBuf};

use sen614_core::{
    error::{LauncherError, Result},
    services::{host, processes},
};

use super::contract::Game;

const VALIDATE_SCRIPT: &str = r#"
import pathlib, sys, xml.etree.ElementTree as ET

def fail(message):
    print("ERR " + message)
    sys.exit(0)

try:
    raw = sys.argv[1]
    if any(ord(c) < 32 or c == "\\" for c in raw):
        fail("Caminho incompatível com o mapeamento Wine")
    path = pathlib.Path(raw)
    try:
        path = path.resolve(strict=True)
    except FileNotFoundError:
        parts = path.parts
        if len(parts) >= 4 and parts[1:3] in (("/run", "media"), ("media",)):
            fail("A unidade da pasta do jogo está indisponível. O SSD pode estar bloqueado por senha, desmontado ou desconectado. Abra o disco no gerenciador de arquivos, desbloqueie-o se solicitado e tente novamente. Se a pasta mudou, selecione-a novamente.")
        fail("A pasta do jogo não foi encontrada")
    if not path.is_dir():
        fail("A pasta do jogo não é um diretório")
    text = str(path)
    if any(ord(c) < 32 or c == "\\" for c in text):
        fail("Caminho incompatível com o mapeamento Wine")

    def find(name):
        matches = [entry for entry in path.iterdir() if entry.is_file() and entry.name.casefold() == name.casefold()]
        if len(matches) != 1:
            fail("Arquivo ausente ou ambíguo: " + name)
        return matches[0]

    exe = find("game_scarlett_master.exe")
    shaders = find("shaders.rpf")
    manifest = find("MicrosoftGame.config")
    if shaders.stat().st_size == 0:
        fail("shaders.rpf vazio")
    with exe.open("rb") as handle:
        header = handle.read(64)
        if len(header) < 64 or header[:2] != b"MZ":
            fail("Executável sem cabeçalho PE")
        offset = int.from_bytes(header[60:64], "little")
        handle.seek(offset)
        pe = handle.read(6)
        if len(pe) < 6 or pe[:4] != b"PE\0\0" or pe[4:6] != b"\x64\x86":
            fail("Executável não é PE x86-64")
    data = manifest.read_bytes()
    if len(data) > 131072:
        fail("Manifesto do jogo excede 128 KiB")
    upper = data.upper()
    if b"<!DOCTYPE" in upper or b"<!ENTITY" in upper:
        fail("DTD não é aceito no manifesto")
    try:
        xml = data.decode("utf-8")
        root = ET.fromstring(xml)
    except Exception as error:
        fail("Manifesto XML inválido: " + str(error))
    tag = root.tag.split("}")[-1]
    if tag != "Game":
        fail("Raiz do manifesto deve ser Game")
    titles = []
    for child in list(root):
        child_tag = child.tag.split("}")[-1]
        if child_tag == "TitleId":
            titles.append(child)
    if len(titles) != 1:
        fail("Manifesto incompleto ou TitleId inválido")
    title = (titles[0].text or "").strip()
    if len(title) != 8 or any(c not in "0123456789abcdefABCDEF" for c in title):
        fail("Manifesto incompleto ou TitleId inválido")
    value = int(title, 16)
    if value == 0:
        fail("TitleId zero não é aceito")
    print("OK %08X" % value)
except Exception as error:
    fail(str(error))
"#;

pub fn validate(directory: &Path) -> Result<Game> {
    let mut command = host::command("/usr/bin/python3");
    command.args(["-I", "-c", VALIDATE_SCRIPT]).arg(directory);
    let output = processes::output(&mut command)?;
    let line = output.lines().next().unwrap_or("").trim();
    if let Some(message) = line.strip_prefix("ERR ") {
        return Err(LauncherError::Validation(message.to_string()));
    }
    let Some(hex) = line.strip_prefix("OK ") else {
        return Err(LauncherError::Validation(
            "Resposta inválida da validação da pasta do jogo".into(),
        ));
    };
    let title_id = u32::from_str_radix(hex.trim(), 16)
        .map_err(|_| LauncherError::Validation("TitleId inválido".into()))?;
    Ok(Game {
        directory: PathBuf::from(directory),
        title_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temporary(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("sen614-xmem-game-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn fixture(directory: &Path) {
        let mut pe = vec![0u8; 0x80];
        pe[..2].copy_from_slice(b"MZ");
        pe[60..64].copy_from_slice(&64u32.to_le_bytes());
        pe[64..68].copy_from_slice(b"PE\0\0");
        pe[68..70].copy_from_slice(&[0x64, 0x86]);
        fs::write(directory.join("game_scarlett_master.exe"), pe).unwrap();
        fs::write(directory.join("shaders.rpf"), b"shaders").unwrap();
        fs::write(
            directory.join("MicrosoftGame.config"),
            b"<Game><TitleId>7952987A</TitleId></Game>",
        )
        .unwrap();
    }

    #[test]
    fn validates_game_directory_and_title_id() {
        let directory = temporary("ok");
        fixture(&directory);
        let game = validate(&directory).unwrap();
        assert_eq!(game.title_id, 0x7952_987A);
        assert_eq!(game.directory, directory);

        fs::write(
            directory.join("MicrosoftGame.config"),
            b"<!DOCTYPE x><Game><TitleId>7952987A</TitleId></Game>",
        )
        .unwrap();
        assert!(validate(&directory).is_err());

        fs::write(directory.join("shaders.rpf"), b"").unwrap();
        assert!(validate(&directory).is_err());
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn rejects_ambiguous_files_and_wine_incompatible_paths() {
        let directory = temporary("ambiguous");
        fixture(&directory);
        fs::write(directory.join("SHADERS.RPF"), b"duplicate").unwrap();
        assert!(validate(&directory).is_err());
        assert!(validate(Path::new("/tmp/no such dir")).is_err());
        fs::remove_dir_all(&directory).unwrap();
    }
}
