//! Compact carrier spelling.
//!
//! croma's round-trip carriers (`docs/carriers.md`) have two spellings: the
//! original `[I:croma-<long-name> …]` and the compact `[I:cr <code> …]`, the only
//! one the writer emits. The two line forms, `%%cr <code> …` and `I:cr <code> …`,
//! follow the same rule. Compact is a SPELLING, not a second semantics: this
//! module rewrites a compact carrier into the exact long-form string the
//! existing `parse_*_instruction` functions already understand, so there is one
//! parser per carrier and the two spellings cannot drift apart.

/// The word that opens a compact carrier payload: `[I:cr <code> …]`. It is a
/// whole word, not a prefix — `crx dp=a` is a foreign directive, not a carrier.
pub(crate) const COMPACT_NAMESPACE: &str = "cr";

/// The long name of the one carrier that is always a `%%` line.
pub(crate) const PART_INSTRUMENT_LONG: &str = "croma-musicxml-instrument";

/// The long name of the carrier that also stands on a line before a header `M:`.
pub(crate) const TIME_SYMBOL_LONG: &str = "croma-time-symbol";

/// The registry: (compact code, long-form name). Every carrier has a code, and
/// the code is the only spelling croma writes.
pub(crate) const COMPACT_CARRIERS: [(&str, &str); 23] = [
    ("dp", "croma-direction-placement"),
    ("htx", "croma-harmony-text"),
    ("ht", "croma-harmony-text"),
    ("le", "croma-lyric-extend"),
    ("mr", "croma-meter-restatement"),
    ("kr", "croma-key-restatement"),
    ("ec", "croma-ending-close"),
    ("mf", "croma-musicxml-forward"),
    ("in", "croma-musicxml-instrument"),
    ("ni", "croma-note-instrument"),
    ("ld", "croma-lyric-duplicate"),
    ("tp", "croma-tempo"),
    ("st", "croma-sound-tempo"),
    ("ik", "croma-initial-key"),
    ("im", "croma-initial-meter"),
    ("ts", "croma-time-symbol"),
    ("sb", "croma-musicxml-sequence-backup"),
    ("tu", "croma-musicxml-tuplet"),
    ("ag", "croma-after-grace"),
    ("cc", "croma-clef-cursor"),
    ("bs", "croma-barline-style"),
    ("mn", "croma-measure-number"),
    ("xs", "croma-xvoice-slur"),
];

/// Codes whose fields have a shorter spelling of their own. Every other code
/// only shortens the name; what follows it is the same in both spellings.
const RESPELLED_CODES: [&str; 8] = ["dp", "ht", "htx", "le", "mr", "kr", "ec", "mf"];

/// The fields of a `%%` line that is the carrier `long`, in either spelling.
pub(crate) fn line_carrier_fields(
    directive: &crate::syntax::PreservedDirectiveSyntax,
    long: &str,
) -> Option<String> {
    let (name, value) = (&directive.name.value, &directive.value.value);
    if name.eq_ignore_ascii_case(long) {
        return Some(value.clone());
    }
    let expanded = expand_compact_carrier(&format!("{name} {value}"))?;
    let rest = expanded.strip_prefix(long)?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| rest.trim_start().to_owned())
}

/// Rewrite `cr <code> [fields]` into its long-form equivalent, or `None` when
/// the value is not a registered compact carrier (an unknown code, a bare `cr`,
/// or any other `[I:…]` content). `None` means "not mine" — the caller falls
/// through to the long-form parsers and then to the unknown-instruction path,
/// which is what keeps a foreign `[I:cr …]` from being read as croma state.
pub(crate) fn expand_compact_carrier(value: &str) -> Option<String> {
    let rest = value.trim().strip_prefix(COMPACT_NAMESPACE)?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let (code, fields) = match rest.find(char::is_whitespace) {
        Some(index) => (&rest[..index], rest[index..].trim_start()),
        None => (rest, ""),
    };
    // `code` may itself carry the value (`dp=a`, `le=3`); split it off first.
    let (code, inline_value) = match code.split_once('=') {
        Some((code, value)) => (code, Some(value)),
        None => (code, None),
    };
    match (code, inline_value) {
        ("dp", Some(value)) => {
            let placement = match value {
                "a" => "above",
                "b" => "below",
                _ => return None,
            };
            Some(format!("croma-direction-placement placement={placement}"))
        }
        ("le", Some(verse)) => Some(format!("croma-lyric-extend verse={verse}")),
        ("htx", None) => Some("croma-harmony-text textless=1".to_owned()),
        ("ht", None) if !fields.is_empty() => Some(format!("croma-harmony-text {fields}")),
        ("mr", None) => Some("croma-meter-restatement".to_owned()),
        ("kr", None) => Some("croma-key-restatement".to_owned()),
        ("mf", None) => Some("croma-musicxml-forward".to_owned()),
        ("ec", None) => Some(format!(
            "croma-ending-close {}",
            expand_ending_close(fields)?
        )),
        (code, None) if !RESPELLED_CODES.contains(&code) => {
            let (_, long) = COMPACT_CARRIERS
                .iter()
                .find(|(registered, _)| *registered == code)?;
            Some(format!("{long} {fields}").trim_end().to_owned())
        }
        _ => None,
    }
}

/// The name to report — and to test for warning suppression — for an `[I:…]`
/// no parser claimed: the first whitespace/`=`-delimited word of the payload.
///
/// The compact namespace is the one exception. Its payload is `cr <code>`, so
/// the first word is the bare `cr`, and reporting that would be wrong twice
/// over: every unknown compact carrier would be named identically in the
/// output, and none of them could be silenced, because suppression keys off
/// this same name and `cr` is not a `croma-` prefix. Keeping the code
/// (`cr le`) names the attempted carrier and puts it inside the namespace
/// [`crate::options::is_croma_carrier_name`] recognises. A bare `[I:cr]` has no
/// code to keep, so it stays a foreign directive, as it was before.
pub(crate) fn unknown_directive_name(value: &str) -> String {
    let mut words = value.split_whitespace();
    let first = words.next().unwrap_or_default();
    if first.eq_ignore_ascii_case(COMPACT_NAMESPACE)
        && let Some(code) = words.next()
    {
        let code = directive_token(code);
        return format!("{first} {code}");
    }
    directive_token(first).to_owned()
}

/// A directive token is the word up to its `=`: `le=1` names `le`, not `le=1`.
fn directive_token(word: &str) -> &str {
    word.split('=').next().unwrap_or_default()
}

/// The registry entry whose LONG name this `[I:…]` value uses, as
/// `(long name, compact code)`. Used to warn that a coded carrier was written
/// in its deprecated long spelling.
///
/// `croma-harmony-text` has two codes (`ht` and `htx`) for the same long
/// name; a naive first match always reports `htx` because it is listed
/// first. Report `htx` only when the value carries `textless`, and `ht`
/// otherwise, so the suggested compact spelling matches what the value
/// actually expands to.
pub(crate) fn compact_code_for_long(value: &str) -> Option<(&'static str, &'static str)> {
    let value = value.trim();
    let (matched_code, long) = COMPACT_CARRIERS
        .iter()
        .copied()
        .find(|(_, long)| matches_long_carrier(value, long))?;
    let code = if long == "croma-harmony-text" {
        if value.contains("textless") {
            "htx"
        } else {
            "ht"
        }
    } else {
        matched_code
    };
    Some((long, code))
}

/// Whether `value` (the full `[I:…]` payload) is an occurrence of the given
/// long-form carrier name: the name followed by either end of string or
/// whitespace, so `croma-harmony-text` does not falsely match some longer
/// unrelated name that happens to share the prefix.
fn matches_long_carrier(value: &str, long: &str) -> bool {
    value
        .strip_prefix(long)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// `t=s l=r n="1"` -> `type=stop location=right number="1"`. The `n=` label is
/// payload (it can hold `1-2` ranges or comma lists), so it is passed through
/// with its key renamed and its value untouched. Unlike other carriers'
/// free-text fields, `number` has no `-hex=` variant: the writer
/// (`ending_number_value` in `to_abc.rs`) only ever builds it from digits,
/// `-`, and `,`, which `needs_hex_inline_carrier` never flags, so a `n-hex=`
/// field cannot come from croma's own writer. A hand-written one falls
/// through to `None` here and is handled by the caller's unknown-instruction
/// path, same as any other unrecognised field.
fn expand_ending_close(fields: &str) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for field in split_fields(fields) {
        let (key, value) = field.split_once('=')?;
        let expanded = match (key, value) {
            ("t", "s") => "type=stop".to_owned(),
            ("t", "d") => "type=discontinue".to_owned(),
            ("l", "l") => "location=left".to_owned(),
            ("l", "r") => "location=right".to_owned(),
            ("n", value) => format!("number={value}"),
            _ => return None,
        };
        out.push(expanded);
    }
    (!out.is_empty()).then(|| out.join(" "))
}

/// Split a field list on whitespace that is OUTSIDE double quotes, so a quoted
/// value keeps its spaces (`n="1, 2"` is one field).
fn split_fields(fields: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut quoted = false;
    let mut escaped = false;
    for (index, ch) in fields.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ch if ch.is_whitespace() && !quoted => {
                if let Some(begin) = start.take() {
                    out.push(&fields[begin..index]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(index);
                }
            }
        }
    }
    if let Some(begin) = start {
        out.push(&fields[begin..]);
    }
    out
}

#[cfg(test)]
#[path = "carrier_tests.rs"]
mod tests;
