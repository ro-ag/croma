//! The canonical, token-preserving formatting engine.
//!
//! Musical tokens are copied verbatim by their source byte span; only the
//! whitespace *between* tokens, blank-line runs, and the final newline are
//! normalized. Because no musical byte is ever reconstructed, the formatting is
//! lossless by construction, and collapsing a run of spaces to a single space
//! preserves beaming (a break stays a break; adjacency stays adjacency).

use std::collections::HashMap;

use croma_core::{MusicLine, MusicTokenKind, ParseOptions, SourceText, parse_document};

/// Produce the canonical formatting of `source`.
pub(crate) fn format(source: &str, options: ParseOptions) -> String {
    let report = parse_document(source, options);
    let document = report.value;

    let mut music_lines: HashMap<usize, &MusicLine> = HashMap::new();
    for tune in &document.music.tunes {
        for line in &tune.lines {
            music_lines.insert(line.line_index, line);
        }
    }

    let mut out = String::with_capacity(source.len());
    let mut pending_blank = false;

    // The parser's own lines: a bare `\r` ends one too, which `str::lines` misses.
    let lines = SourceText::new(source);
    for (index, raw) in (0..lines.line_count()).filter_map(|n| Some((n, lines.line_text(n)?))) {
        let line = match music_lines.get(&index) {
            Some(music_line) if !music_line.tokens.is_empty() => {
                format_music_body_line(source, music_line, raw)
            }
            _ => raw.trim_end().to_string(),
        };

        if line.is_empty() {
            // Blank line: collapse runs, never emit a leading blank. One ahead
            // of a stray BOM stays: at the start of the file the BOM would
            // turn into the file's own, and the text would read differently.
            pending_blank = !out.is_empty()
                || (lines.line_text(index + 1)).is_some_and(|next| next.starts_with('\u{feff}'));
            continue;
        }

        if pending_blank {
            out.push('\n');
            pending_blank = false;
        }
        out.push_str(&line);
        out.push('\n');
    }

    if lines.has_leading_bom() {
        out.insert(0, '\u{feff}');
    }
    out
}

/// Format a music body line: emit any pre-code prefix (e.g. a leading `V:1`
/// voice marker, which is not covered by the music tokens) verbatim, then the
/// token-reconstructed music.
///
/// Guarded by a never-drop-content invariant: if the reconstruction does not
/// preserve the exact non-whitespace characters of the original line, we fall
/// back to copying the line verbatim (trailing-trimmed only). This makes the
/// engine lossless even where the tokens do not tile the whole line.
fn format_music_body_line(source: &str, line: &MusicLine, raw: &str) -> String {
    let prefix = source
        .get(line.span.start..line.code_span.start)
        .unwrap_or("")
        .trim_start();
    let code = format_music_line(source, line);
    let candidate = format!("{prefix}{code}");
    let candidate = candidate.trim_end();

    if non_whitespace_eq(candidate, raw) {
        candidate.to_string()
    } else {
        raw.trim_end().to_string()
    }
}

/// True if `a` and `b` have the same non-whitespace characters in the same order.
fn non_whitespace_eq(a: &str, b: &str) -> bool {
    a.chars()
        .filter(|c| !c.is_whitespace())
        .eq(b.chars().filter(|c| !c.is_whitespace()))
}

/// Reconstruct one music line from its classified tokens: copy each top-level
/// non-space token verbatim, collapse each whitespace run to a single space, and
/// drop leading/trailing whitespace.
///
/// The token list is not a clean tiling: a container token (`Chord`,
/// `GraceGroup`, …) spans the whole `[...]`/`{...}` *and any leading
/// attachments*, while the inner `Pitch`/`ChordSymbol`/`Length` tokens — and
/// even a preceding `GraceGroup` token — are also listed with spans inside it,
/// sometimes before the container in list order. We therefore emit only the
/// top-level tokens (those not strictly contained in another), copying each
/// verbatim so internal spacing is preserved and nothing is emitted twice.
fn format_music_line(source: &str, line: &MusicLine) -> String {
    let tokens = &line.tokens;
    let mut out = String::new();
    let mut pending_space = false;
    let mut previous_end = None;

    for (index, token) in tokens.iter().enumerate() {
        if is_contained(token, tokens, index) {
            continue; // nested inside a larger container token
        }
        match token.kind {
            MusicTokenKind::Whitespace => pending_space = true,
            _ => {
                let slice = source.get(token.span.start..token.span.end).unwrap_or("");
                // A gap no token stands for (between a `\` and a `%` comment).
                let gap = previous_end.and_then(|end| source.get(end..token.span.start));
                pending_space |= gap.is_some_and(|gap| gap.starts_with(char::is_whitespace));
                previous_end = Some(token.span.end);
                if !out.is_empty() && pending_space {
                    out.push(' ');
                }
                out.push_str(slice);
                pending_space = false;
            }
        }
    }

    out.trim_end().to_string()
}

/// True if `token` (at `index`) is strictly contained within some other token —
/// i.e. it is a child of a larger container and must not be emitted on its own.
fn is_contained(
    token: &croma_core::MusicToken,
    tokens: &[croma_core::MusicToken],
    index: usize,
) -> bool {
    let span = token.span;
    let width = span.end.saturating_sub(span.start);
    tokens.iter().enumerate().any(|(other_index, other)| {
        other_index != index
            && other.span.start <= span.start
            && span.end <= other.span.end
            && other.span.end.saturating_sub(other.span.start) > width
    })
}
