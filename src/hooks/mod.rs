//! The hook registry.
//!
//! Each hook lives in its own module and exposes `run(args) -> i32`. `dispatch`
//! maps a hook id onto its implementation; `HOOKS` drives `commit-hooks --list`.
//!
//! Only the hooks this tool is actually used for are implemented: the
//! file checks driven by the author's global git hook, plus the three
//! commit-message rules it enforces.

pub mod check_added_large_files;
pub mod check_case_conflict;
pub mod check_commit_trailer;
pub mod check_docstring_first;
pub mod check_english_message;
pub mod check_executables_have_shebangs;
pub mod check_json;
pub mod check_merge_conflict;
pub mod check_symlinks;
pub mod check_vcs_permalinks;
pub mod check_xml;
pub mod commit_msg_common;
pub mod debug_statements;
pub mod docs_skip_ci;
pub mod end_of_file_fixer;
pub mod mixed_line_ending;
pub mod require_signed_commit;
pub mod requirements_txt_fixer;
pub mod shebang_common;
pub mod trailing_whitespace_fixer;

/// `(hook id, short description)` pairs, used by `commit-hooks --list`.
pub const HOOKS: &[(&str, &str)] = &[
    (
        "check-added-large-files",
        "prevents giant files from being committed",
    ),
    (
        "check-case-conflict",
        "checks for files that would conflict in case-insensitive filesystems",
    ),
    (
        "check-english-message",
        "rejects non-English scripts in a commit message",
    ),
    (
        "check-commit-trailer",
        "requires a fixed trailer as the commit message's last line",
    ),
    (
        "check-docstring-first",
        "checks that a module has a single docstring at the top of the file",
    ),
    (
        "check-executables-have-shebangs",
        "ensures that (non-binary) executables have a shebang",
    ),
    ("check-json", "checks json files for parseable syntax"),
    (
        "check-merge-conflict",
        "checks for files that contain merge conflict strings",
    ),
    (
        "check-symlinks",
        "checks for symlinks which do not point to anything",
    ),
    (
        "check-vcs-permalinks",
        "ensures that links to vcs websites are permalinks",
    ),
    ("check-xml", "checks xml files for parseable syntax"),
    (
        "debug-statements",
        "checks for debugger imports and py37+ breakpoint() calls",
    ),
    (
        "docs-skip-ci",
        "requires docs commit subjects to end with [skip ci]",
    ),
    (
        "end-of-file-fixer",
        "ensures files end with exactly one newline",
    ),
    ("mixed-line-ending", "replaces or checks mixed line ending"),
    (
        "require-signed-commit",
        "requires commit.gpgsign to be enabled",
    ),
    (
        "requirements-txt-fixer",
        "sorts entries in requirements.txt",
    ),
    ("trailing-whitespace", "trims trailing whitespace"),
];

/// Run the hook identified by `id` with the remaining command-line `args`.
///
/// Returns `None` when `id` does not name a known hook; the caller turns that
/// into a usage error.
pub fn dispatch(id: &str, args: &[String]) -> Option<i32> {
    match id {
        "check-added-large-files" => Some(check_added_large_files::run(args)),
        "check-case-conflict" => Some(check_case_conflict::run(args)),
        "check-english-message" => Some(check_english_message::run(args)),
        "check-commit-trailer" => Some(check_commit_trailer::run(args)),
        "check-docstring-first" => Some(check_docstring_first::run(args)),
        "check-executables-have-shebangs" => Some(check_executables_have_shebangs::run(args)),
        "check-json" => Some(check_json::run(args)),
        "check-merge-conflict" => Some(check_merge_conflict::run(args)),
        "check-symlinks" => Some(check_symlinks::run(args)),
        "check-vcs-permalinks" => Some(check_vcs_permalinks::run(args)),
        "check-xml" => Some(check_xml::run(args)),
        "debug-statements" => Some(debug_statements::run(args)),
        "docs-skip-ci" => Some(docs_skip_ci::run(args)),
        "end-of-file-fixer" => Some(end_of_file_fixer::run(args)),
        "mixed-line-ending" => Some(mixed_line_ending::run(args)),
        "require-signed-commit" => Some(require_signed_commit::run(args)),
        "requirements-txt-fixer" => Some(requirements_txt_fixer::run(args)),
        "trailing-whitespace" => Some(trailing_whitespace_fixer::run(args)),
        _ => None,
    }
}
