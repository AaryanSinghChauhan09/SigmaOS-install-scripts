// SPDX-License-Identifier: GPL-3.0-or-later
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: sigmaos-install-scripts <command>");
        eprintln!("commands: add remove list list-phase show save load");
        return Ok(());
    }

    // Load persisted registry so mutations build on prior state; each CLI
    // invocation is a new process.
    let state_path = sigmaos_install_scripts::ScriptRegistry::state_path();
    let mut registry = if state_path.exists() {
        sigmaos_install_scripts::ScriptRegistry::load_from(&state_path)?
    } else {
        sigmaos_install_scripts::ScriptRegistry::new()
    };

    match args[0].as_str() {
        "add" => {
            if args.len() < 4 {
                return Err(
                    "usage: sigmaos-install-scripts add <name> <phase> <content> [description]"
                        .into(),
                );
            }
            let phase: sigmaos_install_scripts::ScriptPhase = args[2].parse()?;
            let mut script =
                sigmaos_install_scripts::InstallScript::new(&args[1], phase, &args[3])?;
            if args.len() > 4 {
                script = script.with_description(&args[4]);
            }
            registry.add_script(script)?;
            registry.save_to(&state_path)?;
            println!("script '{}' added at phase '{}'", args[1], args[2]);
        }
        "remove" => {
            if args.len() != 2 {
                return Err("usage: sigmaos-install-scripts remove <name>".into());
            }
            registry.remove_script(&args[1])?;
            registry.save_to(&state_path)?;
            println!("script '{}' removed", args[1]);
        }
        "list" => {
            for script in registry.list_all() {
                println!(
                    "{}: {} ({})",
                    script.name,
                    script.phase.as_str(),
                    script.description
                );
            }
        }
        "list-phase" => {
            if args.len() != 2 {
                return Err("usage: sigmaos-install-scripts list-phase <phase>".into());
            }
            let phase: sigmaos_install_scripts::ScriptPhase = args[1].parse()?;
            for script in registry.list_by_phase(phase) {
                println!("{}: {}", script.name, script.description);
            }
        }
        "show" => {
            if args.len() != 2 {
                return Err("usage: sigmaos-install-scripts show <name>".into());
            }
            if let Some(script) = registry.get_script(&args[1]) {
                println!("name: {}", script.name);
                println!("phase: {}", script.phase.as_str());
                println!("description: {}", script.description);
                println!("content:");
                println!("{}", script.content);
            } else {
                eprintln!("script not found: {}", args[1]);
            }
        }
        "save" => {
            registry.save_to(&state_path)?;
            println!("registry saved to {}", state_path.display());
        }
        "load" => {
            registry = sigmaos_install_scripts::ScriptRegistry::load_from(&state_path)?;
            println!(
                "registry loaded from {} ({} scripts)",
                state_path.display(),
                registry.scripts.len()
            );
        }
        _ => return Err(format!("unknown command: {}", args[0]).into()),
    }

    Ok(())
}
