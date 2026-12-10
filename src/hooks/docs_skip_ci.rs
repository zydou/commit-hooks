//! `docs-skip-ci` — require `docs` commit subjects to end with `[skip ci]`.
//!
//! Documentation commits touch no code, so CI never needs to run for them. A
//! `commit-msg` hook receives the message file path as its only filename; this
//! check fails when the subject's Conventional Commit type is `docs` and the
//! subject does not end with the `[skip ci]` suffix. `Revert` commits are
//! exempt, matching the trailer check.
//!
//! The rule only makes sense where CI exists to skip: a repository with no
//! `.github/workflows` YAML has nothing to suppress, so the check passes there.
//! The directory is looked up relative to the work-tree root, which the hook
//! discovers with `git rev-parse --show-toplevel` so the result does not depend
//! on the caller's cwd.

use clap::Parser;
use std::path::Path;

use crate::hooks::commit_msg_common::{conventional_type, subject};

#[derive(Parser)]
#[command(about = "Require docs commit subjects to end with [skip ci].")]
struct Args {
    /// Message file passed by the commit-msg hook.
    filename: String,

    /// The Conventional Commit type whose subjects must carry the suffix.
    #[arg(long = "type", default_value = "docs")]
    commit_type: String,

    /// The required subject suffix.
    #[arg(long = "suffix", default_value = "[skip ci]")]
    suffix: String,

    /// Directory, relative to the work-tree root, that must contain CI config
    /// before the suffix is required. A repository without it has no CI to skip.
    #[arg(long = "workflow-dir", default_value = ".github/workflows")]
    workflow_dir: String,
}

/// Whether any `.yml`/`.yaml` file exists directly under `dir`.
fn has_workflow(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        path.is_file()
            && path.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("yml") || ext.eq_ignore_ascii_case("yaml")
            })
    })
}

/// The work-tree root of the repository being committed to.
///
/// A commit-msg hook runs with the cwd at the work-tree root, while the message
/// file lives under `.git` (or a linked worktree's git dir), so the cwd is the
/// anchor. `git rev-parse --show-toplevel` normalises it and follows a linked
/// worktree to its own root; it fails when run from inside a git dir, so fall
/// back to the cwd. Either way a miss means "no CI", the fail-open case.
fn work_tree_root() -> std::path::PathBuf {
    let output = std::process::Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output();
    match output {
        Ok(out) if out.status.success() => {
            let top = String::from_utf8_lossy(&out.stdout);
            Path::new(top.trim()).to_path_buf()
        }
        _ => std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf()),
    }
}

pub fn run(args: &[String]) -> i32 {
    let args =
        Args::parse_from(std::iter::once("docs-skip-ci".to_owned()).chain(args.iter().cloned()));

    let Ok(raw) = std::fs::read_to_string(&args.filename) else {
        eprintln!("docs-skip-ci: cannot read {}", args.filename);
        return 1;
    };

    let subject = subject(&raw);
    if subject.starts_with("Revert ") {
        return 0;
    }
    if conventional_type(&subject) != Some(args.commit_type.as_str()) {
        return 0;
    }
    // No CI config, nothing to skip: only a repository that runs workflows needs
    // the suffix. An absolute --workflow-dir overrides the work-tree anchor.
    if !has_workflow(&work_tree_root().join(&args.workflow_dir)) {
        return 0;
    }
    if subject.ends_with(&args.suffix) {
        return 0;
    }

    eprintln!(
        "{} commits must end the subject with {}",
        args.commit_type, args.suffix
    );
    eprintln!("  expected suffix:  {}", args.suffix);
    eprintln!("  actual subject:   {subject}");
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fresh empty directory; each call gets a distinct one because tests run
    /// in parallel threads.
    fn temp_dir() -> std::path::PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("docs-skip-ci-{}-{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    /// A directory holding a `ci.yml`, i.e. a repository that has CI configured.
    fn workflows_dir() -> std::path::PathBuf {
        let dir = temp_dir();
        std::fs::write(dir.join("ci.yml"), "on: push\n").expect("write workflow");
        dir
    }

    /// Run against a CI-enabled directory unless `extra` supplies its own
    /// `--workflow-dir`. An absolute path wins over the work-tree root.
    fn run_with(contents: &str, extra: &[&str]) -> i32 {
        let path = crate::util::write_temp_file(contents.as_bytes());
        let mut argv = vec![path.to_string_lossy().into_owned()];
        if !extra.iter().any(|a| *a == "--workflow-dir") {
            argv.push("--workflow-dir".to_owned());
            argv.push(workflows_dir().to_string_lossy().into_owned());
        }
        argv.extend(extra.iter().map(|s| s.to_string()));
        run(&argv)
    }

    #[test]
    fn docs_without_suffix_fails() {
        assert_eq!(run_with("docs: update readme\n\nbody\n", &[]), 1);
    }

    #[test]
    fn docs_with_suffix_passes() {
        assert_eq!(run_with("docs: update readme [skip ci]\n", &[]), 0);
    }

    #[test]
    fn docs_with_scope_and_breaking_pass() {
        assert_eq!(run_with("docs(core): tweak [skip ci]\n", &[]), 0);
        assert_eq!(run_with("docs!: rewrite [skip ci]\n", &[]), 0);
    }

    #[test]
    fn suffix_must_be_at_the_end() {
        assert_eq!(run_with("docs: [skip ci] not last\n", &[]), 1);
    }

    #[test]
    fn other_types_are_unaffected() {
        assert_eq!(run_with("feat: add thing\n", &[]), 0);
    }

    #[test]
    fn revert_is_exempt() {
        assert_eq!(run_with("Revert \"docs: update [nope]\"\n", &[]), 0);
    }

    #[test]
    fn custom_type_and_suffix() {
        assert_eq!(
            run_with(
                "chore: tidy [ci skip]\n",
                &["--type", "chore", "--suffix", "[ci skip]"]
            ),
            0
        );
    }

    #[test]
    fn missing_workflow_dir_skips_the_check() {
        let empty = temp_dir();
        assert_eq!(
            run_with(
                "docs: update readme\n",
                &["--workflow-dir", &empty.to_string_lossy()]
            ),
            0
        );
    }

    #[test]
    fn workflow_dir_without_yaml_skips_the_check() {
        let dir = temp_dir();
        std::fs::write(dir.join("README.md"), "no workflows\n").expect("write file");
        assert_eq!(
            run_with(
                "docs: update readme\n",
                &["--workflow-dir", &dir.to_string_lossy()]
            ),
            0
        );
    }

    #[test]
    fn yaml_extension_is_matched_case_insensitively() {
        let dir = temp_dir();
        std::fs::write(dir.join("ci.YAML"), "on: push\n").expect("write workflow");
        assert_eq!(
            run_with(
                "docs: update readme\n",
                &["--workflow-dir", &dir.to_string_lossy()]
            ),
            1
        );
    }
}
