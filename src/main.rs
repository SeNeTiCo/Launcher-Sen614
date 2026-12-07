use std::{path::PathBuf, process::ExitCode};
use victory_xmem_launcher::{
    core::installation::Installer,
    models::version::{APP_VERSION, INITIAL_XMEM_COMMIT},
    services::{dnf, system},
};
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let result = if args.len() == 1 && args[0] == "--version" {
        println!("Launcher Sen614 {APP_VERSION}\nxmem inicial aprovado: {INITIAL_XMEM_COMMIT}");
        Ok(())
    } else if args.len() == 1 && args[0] == "--validate-existing" {
        victory_xmem_launcher::core::reference::validate()
            .map(|p| println!("Ambiente funcional validado: {}", p.display()))
    } else if args.len() == 1 && args[0] == "--diagnose" {
        system::inspect().and_then(|info| {
            println!(
                "Fedora {} | RAM: {} MiB | GPU AMD: {}",
                info.fedora_version, info.ram_mib, info.amd_gpu
            );
            for warning in info.warnings {
                println!("Aviso: {warning}");
            }
            let missing = dnf::missing_packages()?;
            println!(
                "Pacotes ausentes: {}",
                if missing.is_empty() {
                    "nenhum".into()
                } else {
                    missing.join(", ")
                }
            );
            Ok(())
        })
    } else if args.len() == 4 && args[0] == "--configure-updates" {
        let url = args[2].to_str();
        let key = args[3].to_str();
        match (url, key) {
            (Some(url), Some(key)) => victory_xmem_launcher::core::updates::configure(
                std::path::Path::new(&args[1]),
                url,
                key,
            )
            .map(|()| println!("Fonte e chave pública configuradas localmente")),
            _ => Err(victory_xmem_launcher::error::LauncherError::Validation(
                "URL e chave devem ser UTF-8".into(),
            )),
        }
    } else if args.len() == 2 && args[0] == "--check-update" {
        victory_xmem_launcher::core::updates::check(std::path::Path::new(&args[1])).map(|offer| {
            println!(
                "Revisão {} | atualização disponível: {} | commit {}",
                offer.revision, offer.available, offer.release.commit
            )
        })
    } else if (args.len() == 2 || args.len() == 3)
        && args[0] == "--update"
        && (args.len() == 2 || args[2] == "--allow-system-packages")
    {
        victory_xmem_launcher::core::updates::apply(
            std::path::Path::new(&args[1]),
            args.len() == 3,
            |message| println!("{message}"),
        )
    } else if args.len() == 2 && args[0] == "--rollback" {
        victory_xmem_launcher::core::updates::rollback(std::path::Path::new(&args[1]))
            .map(|state| println!("Versão restaurada: {}", state.current.commit))
    } else if args.len() == 2 && args[0] == "--status" {
        victory_xmem_launcher::core::versions::load(std::path::Path::new(&args[1])).map(|state| {
            println!(
                "Ativa: {}\nAnterior: {}\nMaior revisão aceita: {}",
                state.current.commit,
                state
                    .previous
                    .as_ref()
                    .map(|v| v.commit.as_str())
                    .unwrap_or("nenhuma"),
                state.highest_revision
            );
        })
    } else if args.len() == 2 && args[0] == "--validate-game" {
        victory_xmem_launcher::services::game::validate(std::path::Path::new(&args[1]))
            .map(|game| println!("Arquivos básicos validados. TitleId: {:08X}", game.title_id))
    } else if args.len() == 3 && args[0] == "--select-game" {
        victory_xmem_launcher::core::execution::select_game(
            std::path::Path::new(&args[1]),
            std::path::Path::new(&args[2]),
        )
        .map(|game| println!("Pasta salva. TitleId: {:08X}", game.title_id))
    } else if args.len() == 2 && (args[0] == "--prepare" || args[0] == "--play") {
        use victory_xmem_launcher::{
            core::execution::{self, RunMode},
            services::session::SessionEvent,
        };
        let modes = if args[0] == "--play" {
            vec![RunMode::Play]
        } else {
            vec![RunMode::Shaders, RunMode::Warm]
        };
        let task = execution::start(PathBuf::from(&args[1]), modes);
        while let Ok(event) = task.events.recv() {
            match event {
                SessionEvent::Started { mode, .. } => println!("Iniciando {mode}"),
                SessionEvent::Progress {
                    completed,
                    total,
                    unit,
                } => println!(
                    "{unit}: {completed}{}",
                    total.map(|n| format!(" de {n}")).unwrap_or_default()
                ),
                SessionEvent::Finished { success, cancelled } => {
                    println!("Etapa encerrada: sucesso={success}, cancelada={cancelled}")
                }
                _ => {}
            }
        }
        task.wait().and_then(|result| {
            if result.success {
                Ok(())
            } else {
                Err(victory_xmem_launcher::error::LauncherError::Validation(
                    format!(
                        "Execução encerrada com código {:?}; consulte {}",
                        result.code,
                        result.log.display()
                    ),
                ))
            }
        })
    } else if (args.len() == 2 || args.len() == 3)
        && args[0] == "--install"
        && (args.len() == 2 || args[2] == "--allow-system-packages")
    {
        Installer::new(PathBuf::from(&args[1]))
            .and_then(|installer| installer.run(args.len() == 3, |event| println!("{event}")))
    } else if args.is_empty() {
        victory_xmem_launcher::ui::run()
            .map_err(victory_xmem_launcher::error::LauncherError::Validation)
    } else {
        eprintln!(
            "Uso: victory-xmem-launcher [--version | --diagnose | --validate-game PASTA | --select-game INSTALACAO PASTA | --prepare INSTALACAO | --play INSTALACAO | --status INSTALACAO | --configure-updates INSTALACAO URL CHAVE_HEX | --check-update INSTALACAO | --update INSTALACAO [--allow-system-packages] | --rollback INSTALACAO | --install INSTALACAO [--allow-system-packages]]"
        );
        return ExitCode::from(2);
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
