//! Shared helpers for the commit-message hooks.
//!
//! `check-commit-trailer` and `docs-skip-ci` both operate on the message file
//! git hands a `commit-msg` hook, and both need the same three views of it:
//! the message with git's comment lines stripped (so the first line is the real
//! subject), the last meaningful line (so a trailer can be required to end the
//! message rather than merely the file), and the leading type of a Conventional
//! Commit subject. Keeping them here keeps the two hooks consistent.

/// Strip comment lines the way `git stripspace --strip-comments` does.
///
/// git writes template comments into the message file but strips them before
/// storing the commit; a hook that reads the raw file would otherwise see the
/// editor template (`# Please enter the commit message...`) as content. This
/// drops every line whose first character is `#`, and the trailing blank lines
/// git's stripspace also removes. CRLF line endings are normalised to LF.
pub fn strip_comments(raw: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for line in raw.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.starts_with('#') {
            continue;
        }
        kept.push(line);
    }
    while kept.last().is_some_and(|l| l.is_empty()) {
        kept.pop();
    }
    kept.join("\n")
}

/// The message's subject: its first line after comment stripping.
pub fn subject(raw: &str) -> String {
    strip_comments(raw)
        .split('\n')
        .next()
        .unwrap_or("")
        .to_owned()
}

/// The last line of `raw` that is neither blank nor a comment.
///
/// The raw file must be used (not the stripped one): git appends the editor
/// diff below a `# ------------------------ >8 ------------------------` marker,
/// and everything from that marker down is not part of the message. This scans
/// the raw file and stops at the marker, mirroring what git itself truncates
/// the stored message to. Leading and trailing whitespace is trimmed from each
/// line, matching a shell `read`.
pub fn last_meaningful_line(raw: &str) -> String {
    let mut last = String::new();
    for line in raw.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.contains("---- >8 ----") && line.trim_start().starts_with('#') {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        last = trimmed.to_owned();
    }
    last
}

/// The type of a Conventional Commit subject (`docs`, `feat`, `fix`, ...),
/// or `None` when the subject does not start with `<type>` followed by `:` or
/// `(scope):` or `!:`.
///
/// Only the leading token matters: the type is the run of ASCII letters and
/// digits before the first `(`, `!`, or `:`. A subject that begins with
/// anything else (a Revert, a free-form line) has no type.
pub fn conventional_type(subject: &str) -> Option<&str> {
    let end = subject.find(['(', '!', ':'])?;
    if end == 0 {
        return None;
    }
    let ty = &subject[..end];
    if ty.chars().all(|c| c.is_ascii_alphanumeric()) {
        Some(ty)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_comments_drops_template_and_trailing_blanks() {
        let raw = "feat: x\n\nbody\n\n# Please enter the commit message\n#\n\n";
        assert_eq!(strip_comments(raw), "feat: x\n\nbody");
    }

    #[test]
    fn subject_is_first_line_after_stripping() {
        assert_eq!(subject("# comment\nfix: thing\n\nbody\n"), "fix: thing");
    }

    #[test]
    fn last_meaningful_line_skips_comments_and_trims() {
        let raw = "feat: x\n\n  Co-Authored-By: A <a@b>  \n\n# tail\n";
        assert_eq!(last_meaningful_line(raw), "Co-Authored-By: A <a@b>");
    }

    #[test]
    fn last_meaningful_line_stops_at_scissors() {
        let raw = "feat: x\n\nTrailer\n# ------------------------ >8 ------------------------\ndiff --git a b\n";
        assert_eq!(last_meaningful_line(raw), "Trailer");
    }

    #[test]
    fn conventional_type_reads_leading_token() {
        assert_eq!(conventional_type("docs: a"), Some("docs"));
        assert_eq!(conventional_type("docs(scope): a"), Some("docs"));
        assert_eq!(conventional_type("docs!: a"), Some("docs"));
        assert_eq!(conventional_type("Revert \"docs: a\""), None);
        assert_eq!(conventional_type(": nope"), None);
    }
}
