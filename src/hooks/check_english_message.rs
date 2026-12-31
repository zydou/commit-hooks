//! `check-english-message` — reject non-English scripts in a commit message.
//!
//! A `commit-msg` hook receives the message file path as its only filename.
//! The check reads the message the way git stores it: `#` comment lines and
//! everything below the `git commit -v` scissors marker are ignored, so the
//! Chinese template comments never trigger it.
//!
//! "English" here is deliberately permissive about punctuation and borrowed
//! words: every ASCII character passes, as do general Unicode punctuation,
//! symbols and non-ASCII Latin letters (`café`, `naïve`, `résumé`). Any other
//! alphabetic character is rejected — CJK, Kana, Hangul, Cyrillic, Greek,
//! Arabic and so on — even if it appears only once in the body or a trailer.
//! Script-specific punctuation such as `，` or `。`, and fullwidth/halfwidth
//! Latin forms, are rejected too.
//!
//! The check is purely alphabetic: it has no dictionary and does not judge
//! grammar, spelling or word choice, only the writing system.

use clap::Parser;

use crate::hooks::commit_msg_common::strip_comments;

#[derive(Parser)]
#[command(about = "Reject non-English scripts in a commit message.")]
struct Args {
    /// Message file passed by the commit-msg hook.
    filename: String,
}

/// Characters allowed in an English commit message beyond ASCII, derived from
/// Unicode 15.1: non-ASCII Latin letters (for borrowed words like `café` or
/// `naïve`) plus general-purpose punctuation, symbols, arrows, math and emoji.
/// Fullwidth/CJK presentation forms and script-specific punctuation are left
/// out, as are every other script's letters — so `，`, `。`, `中`, `Ж` and `Ω`
/// all fail while `—`, `…`, `«»`, `✓`, `µ` and `é` pass.
const ALLOWED_NON_ASCII: &[std::ops::RangeInclusive<u32>] = &[
    0x00A1..=0x00A9,
    0x00AB..=0x00AC,
    0x00AE..=0x00B1,
    0x00B4..=0x00B8,
    0x00BB..=0x00BB,
    0x00BF..=0x00D6,
    0x00D8..=0x00F6,
    0x00F8..=0x02AF,
    0x02C2..=0x02C5,
    0x02D2..=0x02DB,
    0x02DD..=0x02DF,
    0x02E5..=0x02EB,
    0x02ED..=0x02ED,
    0x02EF..=0x02FF,
    0x1D00..=0x1D25,
    0x1D62..=0x1D65,
    0x1D6B..=0x1D77,
    0x1D79..=0x1D9A,
    0x1E00..=0x1EFF,
    0x2010..=0x2027,
    0x2030..=0x205D,
    0x207A..=0x207E,
    0x208A..=0x208E,
    0x2090..=0x209C,
    0x20A0..=0x20C0,
    0x2100..=0x2101,
    0x2103..=0x2106,
    0x2108..=0x2109,
    0x2114..=0x2114,
    0x2116..=0x2118,
    0x211E..=0x2123,
    0x2125..=0x2125,
    0x2127..=0x2127,
    0x2129..=0x2129,
    0x212E..=0x212E,
    0x213A..=0x213B,
    0x2140..=0x2144,
    0x214A..=0x214D,
    0x214F..=0x214F,
    0x2184..=0x2184,
    0x2190..=0x2209,
    0x220B..=0x220C,
    0x220E..=0x22ED,
    0x22EF..=0x22F3,
    0x22F5..=0x22F6,
    0x22F8..=0x22FB,
    0x22FD..=0x22FD,
    0x22FF..=0x237E,
    0x2380..=0x23CF,
    0x23D1..=0x23FF,
    0x2500..=0x26A7,
    0x26A9..=0x2775,
    0x2794..=0x27BF,
    0x2900..=0x2999,
    0x299B..=0x29CF,
    0x29D1..=0x2A60,
    0x2A62..=0x2AE1,
    0x2AE3..=0x2AE3,
    0x2AE5..=0x2AEE,
    0x2AF1..=0x2B73,
    0x2B76..=0x2B7E,
    0x2B80..=0x2B95,
    0x2B97..=0x2BFF,
    0x2C60..=0x2C7C,
    0x2C7E..=0x2C7F,
    0x2E00..=0x2E2E,
    0x2E30..=0x2E3C,
    0x2E3E..=0x2E5D,
    0xA722..=0xA76F,
    0xA771..=0xA787,
    0xA78B..=0xA7CA,
    0xA7D0..=0xA7D1,
    0xA7D3..=0xA7D3,
    0xA7D5..=0xA7D9,
    0xA7F5..=0xA7F7,
    0xA7FA..=0xA7FF,
    0xAB30..=0xAB5A,
    0xAB60..=0xAB64,
    0xAB66..=0xAB68,
    0xFB00..=0xFB06,
    0x1DF00..=0x1DF1E,
    0x1DF25..=0x1DF2A,
    0x1F000..=0x1F02B,
    0x1F030..=0x1F093,
    0x1F0A0..=0x1F0AE,
    0x1F0B1..=0x1F0BF,
    0x1F0C1..=0x1F0CF,
    0x1F0D1..=0x1F0F5,
    0x1F10D..=0x1F1AD,
    0x1F1E6..=0x1F202,
    0x1F210..=0x1F23B,
    0x1F240..=0x1F248,
    0x1F250..=0x1F251,
    0x1F260..=0x1F265,
    0x1F300..=0x1F537,
    0x1F53A..=0x1F6A5,
    0x1F6A7..=0x1F6D7,
    0x1F6DC..=0x1F6E8,
    0x1F6EA..=0x1F6EC,
    0x1F6F0..=0x1F6FC,
    0x1F700..=0x1F776,
    0x1F77B..=0x1F7D9,
    0x1F7E0..=0x1F7EB,
    0x1F7F0..=0x1F7F0,
    0x1F800..=0x1F80B,
    0x1F810..=0x1F847,
    0x1F850..=0x1F859,
    0x1F860..=0x1F887,
    0x1F890..=0x1F8AD,
    0x1F8B0..=0x1F8B1,
    0x1F900..=0x1FA53,
    0x1FA60..=0x1FA6D,
    0x1FA70..=0x1FA7C,
    0x1FA80..=0x1FA88,
    0x1FA90..=0x1FABD,
    0x1FABF..=0x1FAC5,
    0x1FACE..=0x1FADB,
    0x1FAE0..=0x1FAE8,
    0x1FAF0..=0x1FAF8,
];

/// The message content git would store: comments stripped and truncated at the
/// scissors line. `strip_comments` drops `#` lines and trailing blank lines;
/// the scissors line itself starts with `#`, so stopping there is enough.
fn message_body(raw: &str) -> String {
    let body = raw
        .split("\n# ------------------------ >8 ------------------------")
        .next()
        .unwrap_or(raw);
    strip_comments(body).trim_end_matches('\n').to_owned()
}

/// Whether a character may appear in an English commit message.
fn is_allowed(c: char) -> bool {
    if c.is_ascii() {
        return true;
    }
    let cp = c as u32;
    ALLOWED_NON_ASCII.iter().any(|range| range.contains(&cp))
}

/// Non-ASCII characters that fail the check, each once, in order of appearance.
fn non_english_chars(body: &str) -> Vec<char> {
    let mut found = Vec::new();
    for c in body.chars() {
        if !is_allowed(c) && !found.contains(&c) {
            found.push(c);
        }
    }
    found
}

pub fn run(args: &[String]) -> i32 {
    let args = Args::parse_from(
        std::iter::once("check-english-message".to_owned()).chain(args.iter().cloned()),
    );

    let Ok(raw) = std::fs::read_to_string(&args.filename) else {
        eprintln!("check-english-message: cannot read {}", args.filename);
        return 1;
    };

    let body = message_body(&raw);
    if body.starts_with("Revert ") {
        return 0;
    }

    let bad = non_english_chars(&body);
    if bad.is_empty() {
        return 0;
    }

    eprintln!("commit message must be written in English");
    eprintln!(
        "  non-English characters: {}",
        bad.iter().collect::<String>()
    );
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::write_temp_file;

    fn check(raw: &str) -> i32 {
        let path = write_temp_file(raw.as_bytes());
        run(&[path.to_string_lossy().into_owned()])
    }

    #[test]
    fn ascii_passes() {
        assert_eq!(
            check("feat(cli): support --verbose flag\n\nExplain the change.\n"),
            0
        );
    }

    #[test]
    fn template_comments_and_scissors_are_ignored() {
        let raw = "feat: add café support\n\n# 中文模板注释\n# ------------------------ >8 ------------------------\ndiff --git a/中文.txt b/中文.txt\n";
        assert_eq!(check(raw), 0);
    }

    #[test]
    fn latin_accents_and_general_punctuation_pass() {
        assert_eq!(check("docs: résumé — café, naïve… «quoted» ✓\n"), 0);
        assert_eq!(check("fix: don't break — it's naïve\n"), 0);
    }

    #[test]
    fn cjk_in_subject_fails() {
        assert_eq!(check("feat: 添加新功能\n"), 1);
    }

    #[test]
    fn cjk_in_body_and_trailer_fails() {
        assert_eq!(
            check("feat: add thing\n\n描述变更\n\nCo-Authored-By: 张三 <a@b>\n"),
            1
        );
    }

    #[test]
    fn other_scripts_fail() {
        for msg in [
            "feat: добавление\n",
            "feat:機能追加\n",
            "feat: 기능 추가\n",
            "feat: προσθήκη\n",
            "feat: إضافة\n",
            "feat: ΑΒΓ\n",
        ] {
            assert_eq!(check(msg), 1, "should reject: {msg}");
        }
    }

    #[test]
    fn script_specific_and_fullwidth_punctuation_fail() {
        assert_eq!(check("feat: 中文，English\n"), 1);
        assert_eq!(check("feat：add thing\n"), 1);
    }

    #[test]
    fn revert_is_exempt() {
        assert_eq!(check("Revert \"feat: 添加新功能\"\n"), 0);
    }

    #[test]
    fn non_english_chars_deduplicates_in_order() {
        assert_eq!(
            non_english_chars("feat: 中文测试 中文"),
            vec!['中', '文', '测', '试']
        );
    }
}
