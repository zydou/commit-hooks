//! `docs-skip-ci` — require `docs` commit subjects to end with `[skip ci]`.
//!
//! Documentation commits touch no code, so CI never needs to run for them. A
//! `commit-msg` hook receives the message file path as its only filename; this
//! check fails when the subject's Conventional Commit type is `docs` and the
//! subject does not end with the `[skip ci]` suffix. `Revert` commits are
//! exempt, matching the trailer check.

use clap::Parser;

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

    fn run_with(contents: &str, extra: &[&str]) -> i32 {
        let path = crate::util::write_temp_file(contents.as_bytes());
        let mut argv = vec![path.to_string_lossy().into_owned()];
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
}
