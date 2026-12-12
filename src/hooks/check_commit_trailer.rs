//! `check-commit-trailer` — require a fixed trailer as the commit message's
//! last line, optionally appending it.
//!
//! A `commit-msg` hook receives the message file path as its only filename. The
//! check fails when the last line of the message (ignoring blank lines and
//! git's `#` comments) is not exactly the expected trailer. With `--add` a
//! missing trailer is inserted instead of failing: before git's scissors line
//! when the message file carries the diff of `git commit -v`, otherwise at the
//! end of the message. `Revert` commits are exempt: their message is generated
//! by git and carries no trailer.

use clap::Parser;

use crate::hooks::commit_msg_common::{last_meaningful_line, subject};

#[derive(Parser)]
#[command(
    about = "Require a fixed trailer as the last line of the commit message (--add appends it when missing)."
)]
struct Args {
    /// Message file passed by the commit-msg hook.
    filename: String,

    /// The trailer that must be the message's last line.
    #[arg(
        long = "trailer",
        default_value = "Co-Authored-By: Claude Code <noreply@anthropic.com>"
    )]
    trailer: String,

    /// Append the trailer when it is missing instead of failing.
    #[arg(long)]
    add: bool,
}

/// Offset of git's scissors line (the `# ---- >8 ----` marker that separates a
/// `git commit -v` message from the diff), or the end of the file.
fn scissors_offset(raw: &str) -> usize {
    let mut offset = 0;
    for line in raw.split('\n') {
        if line.contains("---- >8 ----") && line.trim_start().starts_with('#') {
            return offset;
        }
        offset += line.len() + 1;
    }
    raw.len()
}

/// Insert `trailer` as the message's last meaningful line, before any scissors
/// section, and rewrite the file.
fn add_trailer(filename: &str, raw: &str, trailer: &str) -> i32 {
    let cut = scissors_offset(raw);
    let (before, after) = raw.split_at(cut);
    let body = before.trim_end();
    let sep = if body.is_empty() { "" } else { "\n\n" };
    let updated = format!("{body}{sep}{trailer}\n{after}");
    match std::fs::write(filename, updated) {
        Ok(()) => {
            println!("Added trailer to {filename}");
            0
        }
        Err(err) => {
            eprintln!("check-commit-trailer: cannot write {filename}: {err}");
            1
        }
    }
}

pub fn run(args: &[String]) -> i32 {
    let args = Args::parse_from(
        std::iter::once("check-commit-trailer".to_owned()).chain(args.iter().cloned()),
    );

    let Ok(raw) = std::fs::read_to_string(&args.filename) else {
        eprintln!("check-commit-trailer: cannot read {}", args.filename);
        return 1;
    };

    if subject(&raw).starts_with("Revert ") {
        return 0;
    }

    let last = last_meaningful_line(&raw);
    if last == args.trailer {
        return 0;
    }
    if args.add {
        return add_trailer(&args.filename, &raw, &args.trailer);
    }

    eprintln!("commit message must end with the trailer");
    eprintln!("  expected last line:  {}", args.trailer);
    eprintln!(
        "  actual last line:    {}",
        if last.is_empty() { "<empty>" } else { &last }
    );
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

    fn run_add(contents: &str) -> (i32, String) {
        let path = crate::util::write_temp_file(contents.as_bytes());
        let code = run(&[path.to_string_lossy().into_owned(), "--add".to_owned()]);
        let after = std::fs::read_to_string(&path).unwrap();
        (code, after)
    }

    const T: &str = "Co-Authored-By: Claude Code <noreply@anthropic.com>";

    #[test]
    fn passes_when_trailer_is_last() {
        assert_eq!(run_with(&format!("feat: x\n\nbody\n\n{T}\n"), &[]), 0);
    }

    #[test]
    fn fails_when_trailer_missing() {
        assert_eq!(run_with("feat: x\n\nbody\n", &[]), 1);
    }

    #[test]
    fn fails_when_trailer_not_last() {
        assert_eq!(
            run_with(&format!("feat: x\n\n{T}\n\ntrailing words\n"), &[]),
            1
        );
    }

    #[test]
    fn ignores_template_comments_after_trailer() {
        assert_eq!(
            run_with(
                &format!("feat: x\n\n{T}\n# Please enter the message\n"),
                &[]
            ),
            0
        );
    }

    #[test]
    fn revert_is_exempt() {
        assert_eq!(
            run_with("Revert \"feat: x\"\n\nThis reverts commit abc.\n", &[]),
            0
        );
    }

    #[test]
    fn custom_trailer() {
        assert_eq!(
            run_with(
                "feat: x\n\nSigned-off-by: Me\n",
                &["--trailer", "Signed-off-by: Me"]
            ),
            0
        );
    }

    #[test]
    fn add_appends_when_missing() {
        let (code, after) = run_add("feat: x\n\nbody\n");
        assert_eq!(code, 0);
        assert_eq!(after, format!("feat: x\n\nbody\n\n{T}\n"));
    }

    #[test]
    fn add_is_idempotent() {
        let (_, once) = run_add("feat: x\n");
        let (code, twice) = run_add(&once);
        assert_eq!(code, 0);
        assert_eq!(twice, once);
    }

    #[test]
    fn add_inserts_before_scissors() {
        let (code, after) = run_add(
            "feat: x\n\nbody\n# ------------------------ >8 ------------------------\ndiff\n",
        );
        assert_eq!(code, 0);
        assert_eq!(
            after,
            format!(
                "feat: x\n\nbody\n\n{T}\n# ------------------------ >8 ------------------------\ndiff\n"
            )
        );
    }

    #[test]
    fn add_leaves_existing_trailer_alone() {
        let (code, after) = run_add(&format!("feat: x\n\n{T}\n"));
        assert_eq!(code, 0);
        assert_eq!(after, format!("feat: x\n\n{T}\n"));
    }

    #[test]
    fn add_skips_revert() {
        let (code, after) = run_add("Revert \"feat: x\"\n");
        assert_eq!(code, 0);
        assert_eq!(after, "Revert \"feat: x\"\n");
    }
}
