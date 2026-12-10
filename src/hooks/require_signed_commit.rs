//! `require-signed-commit` — require `commit.gpgsign` to be enabled.
//!
//! A `commit-msg` hook runs before git signs the commit, so the signature
//! itself cannot be inspected here; what can be enforced is the configuration
//! that guarantees signing. `commit.gpgsign` governs every signing backend
//! (GPG and SSH alike), so checking it is backend-agnostic. A one-off
//! `git commit -S` with the config off is therefore blocked - the fix is to set
//! the config, which this hook reports on failure.

use clap::Parser;
use std::path::Path;

#[derive(Parser)]
#[command(about = "Require commit.gpgsign to be enabled so every commit is signed.")]
struct Args {
    /// Commit message file passed by the commit-msg hook; unused, accepted so
    /// the hook works when invoked with the message file argument.
    #[arg(value_name = "FILENAME")]
    filename: Option<String>,
}

/// Whether `commit.gpgsign` resolves to true in the repository at `dir`.
///
/// `git config --get --type=bool` normalises every truthy spelling (`yes`,
/// `on`, `1`) to `true`; an unset key makes git exit non-zero, which reads as
/// "not enabled". `dir` is the message file's parent so the check resolves the
/// same repository the hook is running for, independent of the caller's cwd.
fn gpgsign_enabled(dir: &Path) -> bool {
    let output = std::process::Command::new("git")
        .args(["config", "--get", "--type=bool", "commit.gpgsign"])
        .current_dir(dir)
        .output();
    match output {
        Ok(out) => out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "true",
        Err(_) => false,
    }
}

pub fn run(args: &[String]) -> i32 {
    let args = Args::parse_from(
        std::iter::once("require-signed-commit".to_owned()).chain(args.iter().cloned()),
    );

    let dir = match &args.filename {
        Some(file) => match Path::new(file).parent() {
            // A bare filename has an empty parent; treat it (and a missing one) as the current dir.
            Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
            _ => Path::new(".").to_path_buf(),
        },
        None => Path::new(".").to_path_buf(),
    };

    if gpgsign_enabled(&dir) {
        return 0;
    }

    eprintln!("commits must be signed, but commit.gpgsign is not enabled");
    eprintln!("  enable it globally:  git config --global commit.gpgsign true");
    eprintln!("  or for this repo:    git config commit.gpgsign true");
    1
}
