//! `check-executables-have-shebangs` — executable text files must have a shebang.

use clap::Parser;
use std::io::Write;

use super::shebang_common::{git_ls_files, is_executable, is_executable_mode};
use crate::util::is_text;

#[derive(Parser)]
#[command(about = "Check that executable text files have a shebang.")]
struct Args {
    /// Filenames to check.
    filenames: Vec<String>,
}

fn message(path: &str) {
    let stderr = std::io::stderr();
    let mut h = stderr.lock();
    let _ = writeln!(
        h,
        "{path}: marked executable but has no (or invalid) shebang!\n  \
         If it isn't supposed to be executable, try: `chmod -x {path}`\n  \
         If on Windows, you may also need to: `git add --chmod=-x {path}`\n  \
         If it is supposed to be executable, double-check its shebang."
    );
}

/// Fallback used when the filesystem doesn't track the executable bit
/// (`core.fileMode=false`): inspect the mode recorded in the git index.
fn check_git_filemode(paths: &[String]) -> i32 {
    let mut seen = false;
    let Ok(files) = git_ls_files(paths) else {
        return 1;
    };
    for f in &files {
        if !is_executable_mode(&f.mode) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&f.filename) else {
            continue;
        };
        if is_text(&bytes) && !bytes.starts_with(b"#!") {
            message(&f.filename);
            seen = true;
        }
    }
    seen as i32
}

pub fn run(args: &[String]) -> i32 {
    let args = Args::parse_from(
        std::iter::once("check-executables-have-shebangs".to_owned()).chain(args.iter().cloned()),
    );

    // When the FS doesn't track the executable bit we must consult git's index.
    let fs_tracks_exec_bit = crate::util::cmd_output("git", &["config", "core.fileMode"], None)
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    if fs_tracks_exec_bit == "false" {
        return check_git_filemode(&args.filenames);
    }

    let mut retv = 0;
    for path in &args.filenames {
        if !is_executable(path) {
            continue;
        }
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        if is_text(&bytes) && !bytes.starts_with(b"#!") {
            message(path);
            retv = 1;
        }
    }
    retv
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_on(contents: &[u8], executable: bool) -> i32 {
        use std::os::unix::fs::PermissionsExt;
        let path = crate::util::write_temp_file(contents);
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_mode(if executable { 0o755 } else { 0o644 });
        std::fs::set_permissions(&path, perms).unwrap();
        run(&[path.to_string_lossy().into_owned()])
    }

    #[test]
    fn executable_text_with_shebang_passes() {
        assert_eq!(run_on(b"#!/bin/sh\necho hi\n", true), 0);
    }

    #[test]
    fn executable_text_without_shebang_fails() {
        assert_eq!(run_on(b"echo hi\n", true), 1);
    }

    #[test]
    fn non_executable_files_are_skipped() {
        assert_eq!(run_on(b"echo hi\n", false), 0);
    }

    #[test]
    fn executable_binaries_are_skipped() {
        assert_eq!(run_on(b"\x00\x01\x02", true), 0);
    }
}
