use std::process::ExitCode;
use victory_xmem_launcher::{
    core::{dependencies, ports},
    error::LauncherError,
    services::system,
};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let result = if args.len() == 1 && args[0] == "--version" {
        println!("Sen614 {}", env!("CARGO_PKG_VERSION"));
        Ok(())
    } else if args.len() == 1 && args[0] == "--diagnose" {
        system::inspect().map(|info| {
            println!(
                "{} {} ({}) | RAM: {} MiB | GPU AMD: {}",
                info.distro, info.distro_version, info.arch, info.ram_mib, info.amd_gpu
            );
            for warning in info.warnings {
                println!("Aviso: {warning}");
            }
            let ports = ports::catalog();
            if let Some(port) = ports.first() {
                match dependencies::plan(port.as_ref()) {
                    Ok(plan) if !plan.supported => {
                        println!("Distro sem backend de pacotes suportado")
                    }
                    Ok(plan) => println!(
                        "Pacotes ausentes para {}: {}",
                        port.info().name,
                        if plan.missing_packages.is_empty() {
                            "nenhum".into()
                        } else {
                            plan.missing_packages.join(", ")
                        }
                    ),
                    Err(error) => println!("Não foi possível verificar pacotes: {error}"),
                }
            }
        })
    } else if args.is_empty()
        || (cfg!(feature = "devtools") && args.len() == 1 && args[0] == "--devtools")
    {
        victory_xmem_launcher::ui::run().map_err(LauncherError::Validation)
    } else {
        eprintln!("Uso: victory-xmem-launcher [--version | --diagnose]");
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
