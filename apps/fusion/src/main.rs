use std::process::ExitCode;

use sen614_fusion::{paths, preflight, ui};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--version" {
        println!("Sen614 Fusion {}", env!("CARGO_PKG_VERSION"));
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
            let game_dir = config
                .game_directory
                .as_ref()
                .ok_or_else(|| "Pasta do jogo não configurada".to_string())?;
            let game = xmem::game::validate(game_dir).map_err(|error| error.to_string())?;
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
        return match ui::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    eprintln!(
        "Uso: sen614-fusion [--version | --data-dir | --preflight | --xmem-status | --xmem-dry-run]"
    );
    ExitCode::from(2)
}
