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
    if args.is_empty() {
        return match ui::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    eprintln!("Uso: sen614-fusion [--version | --data-dir | --preflight]");
    ExitCode::from(2)
}
