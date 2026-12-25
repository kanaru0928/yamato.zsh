use std::path::Path;
use std::process::{Command, ExitCode};
use std::{env, fs};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let check = match &args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["screenshot", options @ ..] => {
            return match Command::new(env!("CARGO"))
                .args(["run", "--quiet", "-p", "xtask"])
                .args(["--features", "screenshot", "--bin", "screenshot", "--"])
                .args(options)
                .status()
            {
                Ok(status) if status.success() => ExitCode::SUCCESS,
                Ok(_) => ExitCode::FAILURE,
                Err(error) => {
                    eprintln!("cargo: {error}");
                    ExitCode::FAILURE
                }
            };
        }
        ["build-plugin"] => false,
        ["build-plugin", "--check"] => true,
        _ => {
            eprintln!("usage: cargo xtask build-plugin [--check] | screenshot [--help]");
            return ExitCode::from(2);
        }
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = match xtask::build(&root.join("plugin")) {
        Ok(output) => output,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let path = root.join("yamato.plugin.zsh");
    if check {
        if fs::read_to_string(&path).ok().as_deref() != Some(&output) {
            eprintln!("yamato.plugin.zsh is out of date. Run cargo xtask build-plugin.");
            return ExitCode::FAILURE;
        }
    } else if let Err(error) = fs::write(&path, output) {
        eprintln!("{}: {error}", path.display());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
