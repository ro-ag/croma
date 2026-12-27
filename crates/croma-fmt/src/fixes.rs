//! Safe, pitch-preserving curations applied by [`crate::auto_fix`].
//!
//! Each detector proposes candidate edits against the canonically-formatted
//! source. Every candidate is verified at runtime: applied to a trial string,
//! re-parsed, and kept only if the ordered pitch sequence is unchanged from the
//! original. Anything that would change a note is reverted and reported as
//! skipped. Detached *accidentals* (`^ g`) are deliberately not attempted —
//! joining them adds a sharp, which changes a pitch and the gate would revert.

use std::borrow::Cow;

use croma_core::syntax::tune::LineKind;
use croma_core::{MusicItem, MusicTokenKind, ParseOptions, Span, parse_document};

use crate::verify::{musicxml_of, pitch_seq_of};
use crate::{Change, FixKind, FixResult, FormatOptions, Gate};

/// Diagnostic code the parser emits for a length detached from its note/rest.
const DETACHED_LENGTH_CODE: &str = "abc.music.malformed_length";

/// Format `source` canonically, then apply each verified curation.
pub(crate) fn auto_fix(source: &str, options: FormatOptions) -> FixResult {
    let formatted = crate::engine::format(source, options.parse);

    let mut candidates = resolve_overlaps(collect_candidates(&formatted, options.parse));
    // Apply edits from the end of the buffer first so earlier byte offsets stay
    // valid as we mutate; resolve_overlaps guarantees they never overlap.
    candidates.sort_by_key(|change| std::cmp::Reverse(change.span.start));

    let mut working = GatedSource::new(formatted, options.parse);
    let mut changes = Vec::new();
    let mut skipped = Vec::new();

    for candidate in candidates {
        if working.try_apply(std::slice::from_ref(&candidate)) {
            changes.push(candidate);
        } else {
            skipped.push(candidate);
        }
    }

    // Restore natural (source order) for reporting.
    changes.reverse();
    skipped.reverse();

    FixResult {
        output: crate::engine::format(&working.text, options.parse),
        changes,
        skipped,
    }
}

/// A source being edited from its end towards its start, one gated edit at a time.
///
/// croma lowers the first tune of what it is given, so every edit is checked on
/// the tune it is in: that tune's text behind the file header, which is how it
/// reads on its own. An edit of the header is checked on every tune.
struct GatedSource {
    text: String,
    header_end: usize,
    tunes: Vec<std::ops::Range<usize>>,
    options: ParseOptions,
}

impl GatedSource {
    fn new(text: String, options: ParseOptions) -> Self {
        let report = parse_document(&text, options);
        let tunes: Vec<_> = (report.value.surface.line_map.tunes.iter())
            .map(|tune| tune.span.start..tune.span.end)
            .collect();
        Self {
            header_end: tunes.first().map_or(text.len(), |tune| tune.start),
            text,
            tunes,
            options,
        }
    }

    /// The tune an edit is in, or `None` when it is in none.
    fn tune_of(&self, change: &Change) -> Option<usize> {
        self.tunes
            .iter()
            .position(|tune| tune.start <= change.span.start && change.span.end <= tune.end)
    }

    /// Apply `changes`, all of one kind and one place (a tune, or the header),
    /// last first, if the result passes the gate of that kind.
    fn try_apply(&mut self, changes: &[Change]) -> bool {
        let Some(first) = changes.last() else {
            return false;
        };
        let mut trial = self.text.clone();
        for change in changes {
            trial = apply(&trial, change);
        }
        let grown = |end: usize| (end + trial.len()).saturating_sub(self.text.len());

        let gate = first.kind.gate();
        let place = self.tune_of(first);
        let in_header = first.span.end <= self.header_end;
        let new_header_end = if in_header {
            grown(self.header_end)
        } else {
            self.header_end
        };
        let new_tunes: Vec<_> = (self.tunes.iter())
            .map(|tune| {
                let start = if tune.start > first.span.start {
                    grown(tune.start)
                } else {
                    tune.start
                };
                let end = if tune.end >= first.span.end {
                    grown(tune.end)
                } else {
                    tune.end
                };
                start..end
            })
            .collect();

        let preserved = if gate == Gate::DirectiveTokens {
            // `%%MIDI` is not rendered, so it is gated on a textual invariant:
            // only whitespace inside active directive argument regions may move.
            changes
                .iter()
                .all(|change| directive_tokens_preserved(&change.before, &change.after))
        } else {
            let affected = match place {
                Some(tune) => tune..tune + 1,
                None if in_header => 0..self.tunes.len(),
                None => 0..0,
            };
            // Nothing to compare means nothing is proven.
            !affected.is_empty()
                && affected.into_iter().all(|tune| {
                    let before = alone(&self.text, self.header_end, &self.tunes[tune]);
                    let after = alone(&trial, new_header_end, &new_tunes[tune]);
                    match gate {
                        Gate::Pitch => pitch_preserved(&before, &after, self.options),
                        _ => structure_preserved(&before, &after, self.options),
                    }
                })
        };
        if preserved {
            self.text = trial;
            self.header_end = new_header_end;
            self.tunes = new_tunes;
        }
        preserved
    }
}

/// One tune of `text` behind the file header.
fn alone(text: &str, header_end: usize, tune: &std::ops::Range<usize>) -> String {
    let header = text.get(..header_end).unwrap_or("");
    let tune = text.get(tune.clone()).unwrap_or("");
    format!("{header}{tune}")
}

/// Drop candidates whose spans overlap, preferring the larger span (e.g. a
/// whole-value doubled-tempo collapse over the field-spacing trim of its leading
/// whitespace). The cumulative apply assumes non-overlapping edits.
fn resolve_overlaps(mut candidates: Vec<Change>) -> Vec<Change> {
    candidates.sort_by(|a, b| {
        a.span
            .start
            .cmp(&b.span.start)
            .then(b.span.end.cmp(&a.span.end))
    });
    let mut kept: Vec<Change> = Vec::new();
    let mut last_end = 0;
    for candidate in candidates {
        if candidate.span.start >= last_end {
            last_end = candidate.span.end;
            kept.push(candidate);
        }
    }
    kept
}

/// Detect every candidate curation in `source`.
fn collect_candidates(source: &str, options: ParseOptions) -> Vec<Change> {
    let report = parse_document(source, options);
    let document = &report.value;

    let mut candidates = Vec::new();
    detached_length(source, &report.diagnostics, &mut candidates);
    chord_symbol_in_brackets(source, document, &mut candidates);
    doubled_tempo(source, document, &mut candidates);
    bare_tempo_suffix(source, document, &mut candidates);
    redundant_barlines(source, document, &mut candidates);
    field_spacing(source, document, &mut candidates);
    midi_directive_spacing(source, &mut candidates);
    carrier_compaction(source, document, &mut candidates);
    candidates
}

// --- carrier compaction ----------------------------------------------------
//
// croma's round-trip carriers (`docs/carriers.md`) have two spellings: the
// original `[I:croma-<long-name> …]` and the compact `[I:cr <code> …]` the
// writer emits today. Reading both is croma-core's job; migrating a file from
// the first to the second is this module's.
//
// The migration lives here, in the source-CHANGING lane, on purpose. The
// formatting engine rebuilds each music line and then discards its own rebuild
// unless the rebuild has the line's exact non-whitespace characters — it is
// non-source-changing by construction, so a respelling attempted inside it
// would be silently reverted. `crate::format` therefore runs
// `migrate_carriers` over the source text *before* handing it to the engine,
// and `auto_fix` collects the same rewrites as gated candidates so
// `croma fmt --auto-fix --check` reports them.

/// (long name, compact code) for every carrier. Mirrors
/// `croma_core::lower::carrier::COMPACT_CARRIERS`, which croma-core keeps
/// private (it is an internal detail of a published crate, not API), so the two
/// tables must be changed together — see `docs/carriers.md`, which a test checks
/// this one against.
///
/// `croma-harmony-text` has two codes: `htx` for the textless flag and `ht` for
/// the text-carrying form. It is listed once, under `ht`; `compact_value`
/// chooses between them from the fields.
const COMPACT_CARRIERS: [(&str, &str); 22] = [
    ("croma-direction-placement", "dp"),
    ("croma-harmony-text", "ht"),
    ("croma-lyric-extend", "le"),
    ("croma-meter-restatement", "mr"),
    ("croma-key-restatement", "kr"),
    ("croma-ending-close", "ec"),
    ("croma-musicxml-forward", "mf"),
    ("croma-musicxml-instrument", "in"),
    ("croma-note-instrument", "ni"),
    ("croma-lyric-duplicate", "ld"),
    ("croma-tempo", "tp"),
    ("croma-sound-tempo", "st"),
    ("croma-initial-key", "ik"),
    ("croma-initial-meter", "im"),
    ("croma-time-symbol", "ts"),
    ("croma-musicxml-sequence-backup", "sb"),
    ("croma-musicxml-tuplet", "tu"),
    ("croma-after-grace", "ag"),
    ("croma-clef-cursor", "cc"),
    ("croma-barline-style", "bs"),
    ("croma-measure-number", "mn"),
    ("croma-xvoice-slur", "xs"),
];

/// Rewrite every deprecated long-spelling carrier in `source` to its compact
/// form, and say which were. Returns `source` untouched when there is nothing to
/// migrate, or when no rewrite clears the runtime gate.
///
/// The gate is this crate's premise: no candidate edit is trusted on the
/// strength of its detector alone. It is the same bar `auto_fix` applies to a
/// [`Gate::Structure`] fix — the source must lower, and the migrated source must
/// render byte-identical MusicXML — so plain `format` and `auto_fix` cannot
/// disagree about whether a file needs changing. The extra lowering is paid only
/// by a file that actually holds a migratable carrier: `carrier_candidates`
/// returns empty (before parsing) for everything else.
pub(crate) fn migrate_carriers(source: &str, options: ParseOptions) -> (Cow<'_, str>, Vec<Change>) {
    let mut candidates = carrier_candidates(source, options);
    if candidates.is_empty() {
        return (Cow::Borrowed(source), Vec::new());
    }
    // Apply from the end so earlier byte offsets stay valid; the spans come
    // from distinct fields, so they never overlap.
    candidates.sort_by_key(|change| std::cmp::Reverse(change.span.start));
    let mut working = GatedSource::new(source.to_string(), options);
    let places: Vec<_> = candidates
        .iter()
        .map(|change| working.tune_of(change))
        .collect();
    let mut changes = Vec::new();
    let mut start = 0;
    while start < candidates.len() {
        let length = (places[start..].iter())
            .take_while(|place| **place == places[start])
            .count();
        // One comparison for all of a tune's carriers, one each only if it fails.
        let together = &candidates[start..start + length];
        if places[start].is_some() && working.try_apply(together) {
            changes.extend_from_slice(together);
        } else {
            for change in together {
                if working.try_apply(std::slice::from_ref(change)) {
                    changes.push(change.clone());
                }
            }
        }
        start += length;
    }
    if changes.is_empty() {
        return (Cow::Borrowed(source), changes);
    }
    changes.reverse();
    (Cow::Owned(working.text), changes)
}

/// The long spelling of the `!cr-td-…!` decoration, up to its first value.
const TUPLET_DISPLAY_LONG: &str = "musicxml-tuplet-detail-v1-b";

/// Every carrier respelling `source` could have, in source order, ungated.
fn carrier_candidates(source: &str, options: ParseOptions) -> Vec<Change> {
    // Parsing is the expensive part and the overwhelming majority of ABC files
    // contain no carrier at all; every long spelling contains one of these.
    if !source.contains("croma-") && !source.contains(TUPLET_DISPLAY_LONG) {
        return Vec::new();
    }
    let report = parse_document(source, options);
    let mut out = Vec::new();
    carrier_compaction(source, &report.value, &mut out);
    out
}

/// `[I:croma-lyric-extend verse=1]` → `[I:cr le=1]`: propose the compact
/// spelling for each inline `[I:…]` field, `I:` line, and `%%` line holding a
/// carrier.
///
/// The spans come from the parser's own inline-field items rather than from a
/// text scan, which is what makes this safe around ABC's escapes: a `[I:…]`
/// sequence inside a `%` comment or inside a quoted chord symbol/annotation is
/// never an inline field, so it is never seen here, and the value span the
/// parser hands over already ends at the field's closing `]`.
fn carrier_compaction(source: &str, document: &croma_core::AbcDocument, out: &mut Vec<Change>) {
    for tune in &document.music.tunes {
        for line in &tune.lines {
            for item in &line.items {
                if let MusicItem::InlineField(inline) = item
                    && inline.code == 'I'
                {
                    propose_compact(source, inline.value.span, out);
                }
            }
            for token in &line.tokens {
                let start = token.span.start + 1;
                let is_long = token.kind == MusicTokenKind::Decoration
                    && (source.get(start..token.span.end))
                        .is_some_and(|name| name.starts_with(TUPLET_DISPLAY_LONG));
                if is_long {
                    out.push(Change {
                        kind: FixKind::CarrierCompaction,
                        span: Span {
                            start,
                            end: start + TUPLET_DISPLAY_LONG.len(),
                        },
                        before: TUPLET_DISPLAY_LONG.to_owned(),
                        after: "cr-td-".to_owned(),
                    });
                }
            }
        }
    }
    for line in &document.surface.line_map.lines {
        let end = (line.trailing_comment).map_or(line.text_span.end, |comment| comment.start);
        let start = match (line.kind, line.field) {
            (LineKind::InformationField, Some(field)) if field.code == 'I' => {
                field.value_span.start
            }
            (LineKind::StylesheetDirective, _) => line.content_span.start + "%%".len(),
            _ => continue,
        };
        propose_compact(source, Span { start, end }, out);
    }
}

/// Propose the compact spelling of the payload at `span`, if it is a carrier in
/// its long one.
fn propose_compact(source: &str, span: Span, out: &mut Vec<Change>) {
    // A span that does not address `source` (never expected — it came from
    // parsing this very string) must not become an empty `before`, whose `apply`
    // would delete the file's prefix.
    let Some(text) = source.get(span.start..span.end) else {
        return;
    };
    let before = text.trim();
    let Some(after) = compact_value(before) else {
        return;
    };
    let start = span.start + (text.len() - text.trim_start().len());
    out.push(Change {
        kind: FixKind::CarrierCompaction,
        span: Span {
            start,
            end: start + before.len(),
        },
        before: before.to_string(),
        after,
    });
}

/// The compact spelling of an `[I:…]` payload, or `None` when the payload is not
/// a coded carrier written in its long form.
///
/// This is the exact inverse of croma-core's `expand_compact_carrier`, and is
/// deliberately strict: a payload whose fields do not match what croma's writer
/// emits is left alone rather than guessed at, because a compact carrier the
/// reader cannot expand is dropped outright instead of falling back.
fn compact_value(value: &str) -> Option<String> {
    let value = value.trim();
    let (long, code) = COMPACT_CARRIERS
        .iter()
        .copied()
        .find(|(long, _)| matches_long_carrier(value, long))?;
    let rest = &value[long.len()..];
    let fields = split_fields(rest.trim_start());
    match code {
        "dp" => match fields.as_slice() {
            ["placement=above"] => Some("cr dp=a".to_owned()),
            ["placement=below"] => Some("cr dp=b".to_owned()),
            _ => None,
        },
        // `textless` wins over any text in croma-core's parser, so the textless
        // form is matched first. The text form's field is passed through
        // verbatim (quotes, escapes, and the `text-hex=` variant included):
        // `cr ht <fields>` expands to `croma-harmony-text <fields>`.
        "ht" => match fields.as_slice() {
            ["textless=1"] => Some("cr htx".to_owned()),
            [only] if only.starts_with("text=") || only.starts_with("text-hex=") => {
                Some(format!("cr ht {only}"))
            }
            _ => None,
        },
        "le" => match fields.as_slice() {
            [verse] => verse
                .strip_prefix("verse=")
                .filter(|verse| is_positive_integer(verse))
                .map(|verse| format!("cr le={verse}")),
            _ => None,
        },
        // Flag carriers: no fields at all, so the code alone says everything.
        "mr" | "kr" | "mf" => fields.is_empty().then(|| format!("cr {code}")),
        "ec" => compact_ending_close(&fields),
        // Every other code only shortens the name.
        _ => Some(format!("cr {code}{rest}")),
    }
}

/// `type=stop location=right number="1"` → `cr ec t=s l=r n="1"`.
///
/// `number` is payload (a `1-2` range or a comma list) so its value is renamed
/// but never rewritten. There is deliberately no `n-hex=` output: croma's writer
/// only ever builds an ending label from digits, `-`, and `,`, so croma-core has
/// no expansion arm for one.
fn compact_ending_close(fields: &[&str]) -> Option<String> {
    let mut close_type = None;
    let mut location = None;
    let mut number = None;
    for field in fields {
        let (key, value) = field.split_once('=')?;
        match (key, value) {
            ("type", "stop") => close_type = Some("s"),
            ("type", "discontinue") => close_type = Some("d"),
            ("location", "left") => location = Some("l"),
            ("location", "right") => location = Some("r"),
            ("number", value) => number = Some(value),
            _ => return None,
        }
    }
    // `location` is optional in both spellings (it defaults to `right`); the
    // other two are required, and without them the long form does not parse
    // either.
    let mut out = format!("cr ec t={}", close_type?);
    if let Some(location) = location {
        out.push_str(&format!(" l={location}"));
    }
    out.push_str(&format!(" n={}", number?));
    Some(out)
}

/// Whether `value` (the whole `[I:…]` payload) is an occurrence of `long`: the
/// name followed by end-of-value or whitespace, so `croma-musicxml-forward` does
/// not match `croma-musicxml-forwarding`.
fn matches_long_carrier(value: &str, long: &str) -> bool {
    value
        .strip_prefix(long)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// Split a carrier's field list on whitespace that is OUTSIDE double quotes, so
/// a quoted value keeps its spaces (`number="1, 2"` is one field). Mirrors
/// croma-core's `split_fields`, so what this treats as one field is what the
/// reader will.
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

/// `K: C` → `K:C`: remove whitespace between an information field's colon and
/// its value. The ABC 2.1 spec writes fields with no space after the colon.
/// Structure-gated, so an alignment-sensitive value (`w:`/`s:`) whose leading
/// whitespace actually matters is reverted rather than mangled.
fn field_spacing(source: &str, document: &croma_core::AbcDocument, out: &mut Vec<Change>) {
    for field in &document.fields.fields {
        let value = source
            .get(field.value_span.start..field.value_span.end)
            .unwrap_or("");
        let leading = value.len() - value.trim_start().len();
        if leading == 0 {
            continue;
        }
        let span = Span {
            start: field.value_span.start,
            end: field.value_span.start + leading,
        };
        out.push(Change {
            kind: FixKind::FieldSpacing,
            span,
            before: source.get(span.start..span.end).unwrap_or("").to_string(),
            after: String::new(),
        });
    }
}

/// `%%MIDI beat 97 87  77 4` → `%%MIDI beat 97 87 77 4`: collapse whitespace runs
/// inside the argument region of an active (column-0) `%%MIDI` directive. The
/// comment tail is preserved verbatim and inert mid-line `%%MIDI` text (not at
/// column 0, which abc2midi never honors) is ignored. `%%MIDI` is an abc2midi
/// convention (not ABC 2.1) and croma renders no MusicXML for it, so this is
/// gated by the textual directive-token invariant rather than by the score.
fn midi_directive_spacing(source: &str, out: &mut Vec<Change>) {
    let mut offset = 0;
    for line in source.split_inclusive(['\n', '\r']) {
        let content = line.trim_end_matches(['\n', '\r']);
        if let Some((args, comment)) = active_midi(content) {
            let canonical = format!("%%MIDI{}{comment}", collapse_whitespace(args));
            if canonical != content {
                out.push(Change {
                    kind: FixKind::MidiDirectiveSpacing,
                    span: Span {
                        start: offset,
                        end: offset + content.len(),
                    },
                    before: content.to_string(),
                    after: canonical,
                });
            }
        }
        offset += line.len();
    }
}

/// Collapse each maximal run of whitespace in `s` to a single space, keeping at
/// most a single space at each edge — internal spacing is canonicalized without
/// any run vanishing entirely.
fn collapse_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(ch);
            in_ws = false;
        }
    }
    out
}

/// `| |` → `|`, `]||:` → `|:`: collapse a run of bar-line tokens (contiguous or
/// whitespace-separated) to its canonical single boundary. The candidate is a
/// best-effort canonical form; the structure gate (MusicXML equality) proves the
/// collapse rendering-neutral and reverts it otherwise, so legitimate complex
/// bar lines (a real `||` double bar, a final `|]`) are left untouched.
fn redundant_barlines(source: &str, document: &croma_core::AbcDocument, out: &mut Vec<Change>) {
    for tune in &document.music.tunes {
        for line in &tune.lines {
            collect_barline_runs(source, line, out);
        }
    }
}

/// Scan one music line's tokens for maximal `{Barline, Whitespace}` runs and
/// propose a canonical collapse for each that is shorter than the original.
fn collect_barline_runs(source: &str, line: &croma_core::MusicLine, out: &mut Vec<Change>) {
    let tokens = &line.tokens;
    let mut index = 0;
    while index < tokens.len() {
        if tokens[index].kind != MusicTokenKind::Barline {
            index += 1;
            continue;
        }
        // Extend over a maximal run of bar-line and interleaved whitespace
        // tokens, remembering the span of the first and last *bar-line* token.
        let run_start = tokens[index].span.start;
        let mut run_end = tokens[index].span.end;
        let mut has_internal_whitespace = false;
        let mut cursor = index + 1;
        let mut pending_whitespace = false;
        while cursor < tokens.len() {
            match tokens[cursor].kind {
                MusicTokenKind::Whitespace => pending_whitespace = true,
                MusicTokenKind::Barline => {
                    has_internal_whitespace |= pending_whitespace;
                    pending_whitespace = false;
                    run_end = tokens[cursor].span.end;
                }
                _ => break,
            }
            cursor += 1;
        }

        let original = source.get(run_start..run_end).unwrap_or("");
        let core: String = original.chars().filter(|c| !c.is_whitespace()).collect();
        // Only bother when there is redundancy to remove: internal spacing, or a
        // run longer than a plain two-character bar line (`||`, `|]`, `[|`),
        // which we leave to the structure gate to keep verbatim.
        if has_internal_whitespace || core.chars().count() > 2 {
            let candidate = canonical_barline(&core);
            if candidate.len() < original.len() {
                out.push(Change {
                    kind: FixKind::RedundantBarline,
                    span: Span {
                        start: run_start,
                        end: run_end,
                    },
                    before: original.to_string(),
                    after: candidate.to_string(),
                });
            }
        }

        index = cursor;
    }
}

/// The canonical single bar line for a whitespace-stripped run, derived from its
/// repeat markers: a trailing `:` opens a repeat (`|:`), a leading `:` closes one
/// (`:|`). A thick `]` in the run is a light-heavy final bar that must survive the
/// collapse — `]||:` is `|]:` (final + repeat-start), not a bare `|:` — otherwise
/// the structure gate rejects the lossy candidate and no simplification is made.
fn canonical_barline(core: &str) -> &'static str {
    let opens_repeat = core.ends_with(':');
    let closes_repeat = core.starts_with(':');
    let has_final = core.contains(']');
    match (has_final, closes_repeat, opens_repeat) {
        (false, true, true) => ":|:",
        (false, false, true) => "|:",
        (false, true, false) => ":|",
        (false, false, false) => "|",
        (true, true, true) => ":|]:",
        (true, false, true) => "|]:",
        (true, true, false) => ":|]",
        (true, false, false) => "|]",
    }
}

/// `g 2` → `g2`: remove the whitespace between a note/rest/chord and a length
/// the parser flagged as detached.
fn detached_length(source: &str, diagnostics: &[croma_core::Diagnostic], out: &mut Vec<Change>) {
    let bytes = source.as_bytes();
    for diagnostic in diagnostics {
        if diagnostic.code != DETACHED_LENGTH_CODE {
            continue;
        }
        let digit_start = diagnostic.span.start;
        // Find the run of spaces immediately before the digit.
        let mut ws_start = digit_start;
        while ws_start > 0 && bytes[ws_start - 1] == b' ' {
            ws_start -= 1;
        }
        if ws_start == digit_start {
            continue; // nothing detached to join
        }
        // The character before the gap must be something a length can attach to.
        let Some(prev) = bytes.get(ws_start - 1).copied() else {
            continue;
        };
        if !can_take_length(prev) {
            continue;
        }
        let span = Span {
            start: ws_start,
            end: digit_start,
        };
        out.push(Change {
            kind: FixKind::DetachedLength,
            span,
            before: source.get(span.start..span.end).unwrap_or("").to_string(),
            after: String::new(),
        });
    }
}

/// True if `byte` is a note letter, rest, chord close, or octave mark — i.e. a
/// token a length suffix may legally follow.
fn can_take_length(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || matches!(byte, b']' | b',' | b'\'')
}

/// `["C"abc]` → `"C"abc`: unwrap a chord whose first member carries a
/// chord-symbol that was written inside the brackets.
fn chord_symbol_in_brackets(
    source: &str,
    document: &croma_core::AbcDocument,
    out: &mut Vec<Change>,
) {
    for tune in &document.music.tunes {
        for line in &tune.lines {
            for item in &line.items {
                let MusicItem::Chord(chord) = item else {
                    continue;
                };
                let Some(close) = chord.close_span else {
                    continue; // unclosed — leave it
                };
                let first_has_symbol = chord
                    .members
                    .first()
                    .is_some_and(|m| !m.note.attachments.chord_symbols.is_empty());
                if !first_has_symbol {
                    continue;
                }
                // Preserve any leading attachment (e.g. a grace group before
                // the `[`), drop only the brackets, keep inner + trailing length.
                let leading = source
                    .get(chord.span.start..chord.open_span.start)
                    .unwrap_or("");
                let inner = source.get(chord.open_span.end..close.start).unwrap_or("");
                let trailing = source.get(close.end..chord.span.end).unwrap_or("");
                let after = format!("{leading}{inner}{trailing}");
                out.push(Change {
                    kind: FixKind::ChordSymbolInBrackets,
                    span: chord.span,
                    before: source
                        .get(chord.span.start..chord.span.end)
                        .unwrap_or("")
                        .to_string(),
                    after,
                });
            }
        }
    }
}

/// `Q:1/4=1/4=160` → `Q:1/4=160`: collapse a tempo whose beat spec is doubled.
fn doubled_tempo(source: &str, document: &croma_core::AbcDocument, out: &mut Vec<Change>) {
    for field in &document.fields.fields {
        if field.code != 'Q' {
            continue;
        }
        let raw = source
            .get(field.value_span.start..field.value_span.end)
            .unwrap_or("");
        let Some(collapsed) = collapse_doubled_tempo(raw.trim()) else {
            continue;
        };
        out.push(Change {
            kind: FixKind::DoubledTempo,
            span: field.value_span,
            before: raw.to_string(),
            after: collapsed,
        });
    }
}

/// If `value` is exactly `BEAT=BEAT=BPM` with the two beat specs equal, return
/// `BEAT=BPM`; otherwise `None`.
fn collapse_doubled_tempo(value: &str) -> Option<String> {
    let parts: Vec<&str> = value.split('=').collect();
    if parts.len() != 3 {
        return None;
    }
    let (first, second, bpm) = (parts[0], parts[1], parts[2]);
    if first != second || !is_beat_spec(first) || !is_positive_integer(bpm) {
        return None;
    }
    Some(format!("{first}={bpm}"))
}

/// `Q:320s` → `Q:320`, `Q:400.` → `Q:400`: strip a non-integer suffix from a
/// bare-number tempo so the strict parser reads the bare integer. The parser
/// rejects these legacy/decimal forms (ABC 2.1 §10.1 defines a bare *integer*),
/// deferring the repair here.
fn bare_tempo_suffix(source: &str, document: &croma_core::AbcDocument, out: &mut Vec<Change>) {
    for field in &document.fields.fields {
        if field.code != 'Q' {
            continue;
        }
        let raw = source
            .get(field.value_span.start..field.value_span.end)
            .unwrap_or("");
        let Some(stripped) = strip_bare_tempo_suffix(raw.trim()) else {
            continue;
        };
        out.push(Change {
            kind: FixKind::BareTempoSuffix,
            span: field.value_span,
            before: raw.to_string(),
            after: stripped,
        });
    }
}

/// If `value` is a bare-number tempo with a non-integer suffix — leading digits
/// followed only by a decimal tail (`400.`, `400.5`) or purely-alphabetic legacy
/// chars (`320s`) — return the leading integer. `None` for a clean integer, a
/// beat spec (`1/4=120`), quoted text, or any value with whitespace or `=`.
fn strip_bare_tempo_suffix(value: &str) -> Option<String> {
    if value.is_empty()
        || value.contains(char::is_whitespace)
        || value.contains('=')
        || value.contains('"')
    {
        return None;
    }
    let digit_len = value
        .chars()
        .take_while(char::is_ascii_digit)
        .map(char::len_utf8)
        .sum::<usize>();
    if digit_len == 0 || digit_len == value.len() {
        // No leading digit, or already a clean integer (nothing to strip).
        return None;
    }
    let rest = &value[digit_len..];
    let benign = rest.chars().all(|c| c == '.' || c.is_ascii_digit())
        || rest.chars().all(|c| c.is_ascii_alphabetic());
    benign.then(|| value[..digit_len].to_string())
}

/// True for a `numerator/denominator` beat spec like `1/4`.
fn is_beat_spec(value: &str) -> bool {
    match value.split_once('/') {
        Some((num, den)) => is_positive_integer(num) && is_positive_integer(den),
        None => false,
    }
}

/// True for a non-empty run of ASCII digits.
fn is_positive_integer(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

/// Apply a candidate edit (a `before` → `after` replacement at `span`).
fn apply(source: &str, change: &Change) -> String {
    let mut out = String::with_capacity(source.len());
    out.push_str(source.get(..change.span.start).unwrap_or(""));
    out.push_str(&change.after);
    out.push_str(source.get(change.span.end..).unwrap_or(""));
    out
}

/// True if `trial` lowers to the same pitch sequence as `before`.
fn pitch_preserved(before: &str, trial: &str, options: ParseOptions) -> bool {
    match pitch_seq_of(before, options) {
        Some(expected) => pitch_seq_of(trial, options) == Some(expected),
        None => false,
    }
}

/// True if `before` and `trial` render to byte-identical MusicXML — i.e. the
/// edit changed no rendered aspect of the score at all.
fn structure_preserved(before: &str, trial: &str, options: ParseOptions) -> bool {
    match musicxml_of(before, options) {
        Some(rendering) => musicxml_of(trial, options).as_ref() == Some(&rendering),
        None => false,
    }
}

/// True if `before` and `trial` differ only in whitespace inside the argument
/// region of active (column-0) `%%MIDI` directive lines. This is the gate for
/// [`FixKind::MidiDirectiveSpacing`]: croma renders no MusicXML for `%%MIDI`, so
/// the structure gate offers no protection; this textual invariant instead
/// proves the edit changed no directive token, no comment, and no other line.
fn directive_tokens_preserved(before: &str, trial: &str) -> bool {
    directive_signature(before) == directive_signature(trial)
}

/// The content signature of `source` for the directive-tokens gate: each line is
/// reduced to its meaning under `%%MIDI` whitespace normalization. Equal
/// signatures imply the only byte differences are collapsible whitespace inside
/// active `%%MIDI` argument regions.
fn directive_signature(source: &str) -> Vec<DirectiveLine> {
    source.split(['\n', '\r']).map(directive_line).collect()
}

/// A line's signature: an active `%%MIDI` directive carries its whitespace-
/// normalized argument tokens and verbatim comment tail; any other line is kept
/// verbatim.
#[derive(PartialEq, Eq)]
enum DirectiveLine {
    Midi { args: String, comment: String },
    Plain(String),
}

fn directive_line(line: &str) -> DirectiveLine {
    match active_midi(line) {
        Some((args, comment)) => DirectiveLine::Midi {
            args: args.split_whitespace().collect::<Vec<_>>().join(" "),
            comment: comment.to_string(),
        },
        None => DirectiveLine::Plain(line.to_string()),
    }
}

/// If `line` is an active column-0 `%%MIDI` directive, split it into its
/// argument region (after the `%%MIDI` keyword, before any `%` comment) and the
/// verbatim comment tail (which includes the leading `%`, or is empty). Returns
/// `None` for any other line — notably an inert mid-line `%%MIDI` tail, which
/// does not begin at column 0 and which abc2midi never honors.
fn active_midi(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("%%MIDI")?;
    // Require a whitespace boundary after the keyword: `%%MIDIfoo` is not the
    // directive, and bare `%%MIDI` has no argument region to normalize.
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some(match rest.find('%') {
        Some(pos) => (&rest[..pos], &rest[pos..]),
        None => (rest, ""),
    })
}

#[cfg(test)]
#[path = "fixes_tests.rs"]
mod tests;
