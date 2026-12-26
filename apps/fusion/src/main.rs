use std::process::ExitCode;

use sen614_fusion::{DISPLAY_NAME, paths, preflight, ui};

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let no_music = args.iter().any(|arg| arg == "--no-music");
    args.retain(|arg| arg != "--no-music");
    if cfg!(feature = "devtools") {
        args.retain(|arg| arg != "--devtools");
    }
    if args.len() == 1 && args[0] == "--version" {
        println!("{DISPLAY_NAME}");
        return ExitCode::SUCCESS;
    }
    if args.len() == 1 && args[0] == "--data-dir" {
        println!("{}", paths::data_root().display());
        return ExitCode::SUCCESS;
    }
    if args.len() == 1 && args[0] == "--preflight" {
        return match preflight::check_system() {
            Ok(report) => {
                println!("{}", preflight::format_report(&report));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Falha no preflight do Fusion: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.len() == 1 && args[0] == "--xmem-status" {
        return match sen614_fusion::ports::xmem::status() {
            Ok(status) => {
                if let Some(root) = &status.root {
                    println!(
                        "Xmem instalado: {} ({})",
                        root.display(),
                        status
                            .source
                            .map(|source| source.label())
                            .unwrap_or("desconhecida")
                    );
                    println!("Commit ativo: {}", status.active_commit.unwrap_or_default());
                    println!(
                        "Commit anterior: {}",
                        status.previous_commit.unwrap_or_else(|| "nenhum".into())
                    );
                } else {
                    println!(
                        "Xmem não instalado. Raiz preferida: {}",
                        sen614_fusion::ports::xmem::fusion_root().display()
                    );
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Falha ao consultar Xmem: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.len() == 1 && args[0] == "--lmb-status" {
        return match sen614_fusion::ports::larp_more_better::status() {
            Ok(status) => {
                if !status.xmem_available() {
                    println!("larp-more-better indisponível: Xmem não instalado/adotado.");
                } else if status.installed {
                    println!(
                        "larp-more-better instalado: {} ({})",
                        status
                            .package
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_default(),
                        if status.manual {
                            "instalação manual"
                        } else {
                            "instalação do Fusion"
                        }
                    );
                    println!(
                        "Versão ativa: {}",
                        status.active_version.clone().unwrap_or_default()
                    );
                    println!(
                        "Versão anterior: {}",
                        status
                            .previous_version
                            .clone()
                            .unwrap_or_else(|| "nenhuma".into())
                    );
                } else {
                    println!("larp-more-better não instalado.");
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Falha ao consultar larp-more-better: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.len() == 1 && args[0] == "--lmb-dry-run" {
        return match sen614_fusion::ports::larp_more_better::dry_run_lines() {
            Ok(lines) => {
                for line in lines {
                    println!("{line}");
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Dry-run do larp-more-better falhou: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.len() == 1 && args[0] == "--larp-status" {
        return match sen614_fusion::ports::larp_xmem::status() {
            Ok(status) => {
                if !status.xmem_available() {
                    println!("larp-xmem indisponível: Xmem não instalado/adotado.");
                } else if status.installed {
                    println!(
                        "larp-xmem instalado: {} ({})",
                        status
                            .package
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_default(),
                        if status.manual {
                            "instalação manual"
                        } else if status.source
                            == Some(sen614_fusion::ports::xmem::Source::LegacyV1)
                        {
                            "v1 adotado no lugar"
                        } else {
                            "instalação do Fusion"
                        }
                    );
                    println!(
                        "Versão ativa: {}",
                        status.active_version.clone().unwrap_or_default()
                    );
                    println!(
                        "Versão anterior: {}",
                        status
                            .previous_version
                            .clone()
                            .unwrap_or_else(|| "nenhuma".into())
                    );
                } else {
                    println!("larp-xmem não instalado.");
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Falha ao consultar larp-xmem: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.len() == 1 && args[0] == "--larp-dry-run" {
        let result = (|| -> std::result::Result<(), String> {
            use sen614_fusion::ports::{larp_xmem as larp, xmem};
            let status = larp::status().map_err(|error| error.to_string())?;
            let package = status
                .package
                .as_ref()
                .ok_or_else(|| "larp-xmem não instalado".to_string())?;
            let xmem_status = xmem::status().map_err(|error| error.to_string())?;
            let xmem_root = xmem_status
                .root
                .as_ref()
                .ok_or_else(|| "Xmem não instalado".to_string())?;
            let game_dir = sen614_fusion::settings::game_directory()
                .map_err(|error| error.to_string())?
                .ok_or_else(|| "Pasta do jogo não configurada em Configurações".to_string())?;
            let game = xmem::game::validate(&game_dir).map_err(|error| error.to_string())?;
            let larp_config =
                larp::contract::load_configuration(xmem_root).map_err(|error| error.to_string())?;
            let save =
                larp::contract::selected_save(xmem_root).map_err(|error| error.to_string())?;
            if larp_config.save_directory.is_some() {
                xmem::saves::validate(&save, game.title_id).map_err(|error| error.to_string())?;
            }
            let state_dir = larp::contract::log_root(xmem_root);
            let spec =
                larp::build_launch_spec_for_test(xmem_root, package, &state_dir, &game, &save)
                    .map_err(|error| error.to_string())?;
            println!("program: {}", spec.program.to_string_lossy());
            println!("cwd: {}", spec.cwd.display());
            for arg in &spec.args {
                let text = arg.to_string_lossy();
                if text.len() > 200 {
                    println!("arg: <script bash de {} bytes>", text.len());
                } else {
                    println!("arg: {text}");
                }
            }
            Ok(())
        })();
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Dry-run do larp-xmem falhou: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.len() == 1 && args[0] == "--xmem-dry-run" {
        let result = (|| -> std::result::Result<(), String> {
            use sen614_fusion::ports::xmem;
            let status = xmem::status().map_err(|error| error.to_string())?;
            let root = status
                .root
                .as_ref()
                .ok_or_else(|| "Xmem não instalado".to_string())?;
            let checkout = status
                .checkout
                .as_ref()
                .ok_or_else(|| "Checkout do Xmem ausente".to_string())?;
            let commit = status
                .active_commit
                .as_deref()
                .ok_or_else(|| "Commit ativo do Xmem ausente".to_string())?;
            xmem::git::validate_revision(checkout, commit).map_err(|error| error.to_string())?;
            xmem::artifacts::validate(checkout).map_err(|error| error.to_string())?;
            let config = xmem::load_config(&status).map_err(|error| error.to_string())?;
            let game_dir = sen614_fusion::settings::game_directory()
                .map_err(|error| error.to_string())?
                .ok_or_else(|| "Pasta do jogo não configurada em Configurações".to_string())?;
            let game = xmem::game::validate(&game_dir).map_err(|error| error.to_string())?;
            if let Some(save_dir) = &config.save_data_directory {
                xmem::saves::validate(save_dir, game.title_id)
                    .map_err(|error| error.to_string())?;
            }
            let log = xmem::logs_dir().join("graphics-runtime.log");
            let spec = xmem::build_launch_spec(
                root,
                checkout,
                &game,
                &config,
                xmem::RunMode::Play,
                false,
                &log,
            )
            .map_err(|error| error.to_string())?;
            println!("program: {}", spec.program.to_string_lossy());
            println!("cwd: {}", spec.cwd.display());
            for arg in &spec.args {
                println!("arg: {}", arg.to_string_lossy());
            }
            for (key, value) in &spec.env {
                println!("env: {}={}", key.to_string_lossy(), value.to_string_lossy());
            }
            for key in &spec.env_remove {
                println!("unset: {}", key.to_string_lossy());
            }
            Ok(())
        })();
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Dry-run do Xmem falhou: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.is_empty() {
        let result = if no_music {
            ui::run_without_music()
        } else {
            ui::run()
        };
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    eprintln!(
        "Uso: sen614-fusion [--version | --data-dir | --preflight | --xmem-status | --xmem-dry-run | --larp-status | --larp-dry-run | --lmb-status | --lmb-dry-run]"
    );
    ExitCode::from(2)
}
