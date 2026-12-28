//! Static documentation tables for hover and completion, sourced from the ABC
//! 2.1 standard and **grounded in what `croma-core` actually recognises** — not
//! invented. By design (static tables), these are pure presentation over the
//! core's existing taxonomy: no new spec, no core change.
//!
//! Two tables:
//!
//! - [`FIELD_KEYS`] — the ABC 2.1 §3.1 information-field set (letter → name +
//!   one-line doc + spec reference). Cross-checked against the field kinds
//!   `croma_core::parse::field` recognises (`X T C O A M L Q P Z N G H K R B D F
//!   S I U V W w m r s`).
//! - [`DECORATIONS`] — one row per name in
//!   `croma_core::musicxml::DECORATION_NAMES` (every decoration the MusicXML
//!   writer maps: notations, dynamics, coda/segno, hairpins, `roll`), aliases
//!   included; a test keeps the two in step. Each entry names the meaning and any
//!   single-char shorthand from `parse::music::shorthand_canonical_name`
//!   (`~ H L M O P S T u v`). Cited to ABC 2.1 §4.14.
//!
//! The doc strings are short Markdown so they render in an LSP `MarkupContent`
//! hover and a `CompletionItem.documentation`.

/// The ABC 2.1 spec page every entry references.
pub const ABC_SPEC_URL: &str = "https://abcnotation.com/wiki/abc:standard:v2.1";

/// One ABC information field: its letter, human name, a one-line description, and
/// the ABC 2.1 section it is defined in.
#[derive(Debug, Clone, Copy)]
pub struct FieldKey {
    /// The single-letter field code (e.g. `X`, `T`, `K`).
    pub letter: char,
    /// The field's name (e.g. "reference number", "tune title").
    pub name: &'static str,
    /// A one-line description of the field's purpose.
    pub doc: &'static str,
    /// The ABC 2.1 section reference (e.g. "§3.1.1").
    pub section: &'static str,
}

impl FieldKey {
    /// The completion insert/label text: the field letter followed by its colon
    /// (`X:`), matching how a header field is written.
    pub fn insert_text(&self) -> String {
        format!("{}:", self.letter)
    }

    /// The Markdown documentation body shown in hover / completion detail.
    pub fn markdown(&self) -> String {
        format!(
            "**`{letter}:`** — {name} (ABC 2.1 {section})\n\n{doc}\n\n[ABC 2.1 standard]({url})",
            letter = self.letter,
            name = self.name,
            section = self.section,
            doc = self.doc,
            url = ABC_SPEC_URL,
        )
    }
}

/// The ABC 2.1 §3.1 information fields, in spec letter order. The set matches the
/// field codes `croma_core` recognises (see `parse::field`): the tune-body /
/// common-field letters `X T C O A M L Q P Z N G H K R B D F S I U V W w m r s`.
///
/// `K` (key) is the field that ends a tune header; `X` (reference number) starts
/// a tune. Both are the high-value completions at a header line start.
pub const FIELD_KEYS: &[FieldKey] = &[
    FieldKey {
        letter: 'X',
        name: "reference number",
        doc: "Starts a tune and gives it a unique number within the file.",
        section: "§3.1.1",
    },
    FieldKey {
        letter: 'T',
        name: "tune title",
        doc: "The title of the tune; may appear more than once for subtitles.",
        section: "§3.1.2",
    },
    FieldKey {
        letter: 'C',
        name: "composer",
        doc: "The composer of the tune.",
        section: "§3.1.3",
    },
    FieldKey {
        letter: 'O',
        name: "origin",
        doc: "The geographic or cultural origin of the tune.",
        section: "§3.1.4",
    },
    FieldKey {
        letter: 'A',
        name: "area",
        doc: "A more specific area within the origin (deprecated in favour of O:).",
        section: "§3.1.5",
    },
    FieldKey {
        letter: 'M',
        name: "meter",
        doc: "The time signature, e.g. `M:4/4`, `M:6/8`, `M:C`, or `M:none`.",
        section: "§3.1.6",
    },
    FieldKey {
        letter: 'L',
        name: "unit note length",
        doc: "The default note length, e.g. `L:1/8`. Defaults from the meter when absent.",
        section: "§3.1.7",
    },
    FieldKey {
        letter: 'Q',
        name: "tempo",
        doc: "The tempo, e.g. `Q:1/4=120` or `Q:\"Allegro\"`.",
        section: "§3.1.8",
    },
    FieldKey {
        letter: 'P',
        name: "parts",
        doc: "In the header, the play order of parts (`P:ABAB`); in the body, a part/section label.",
        section: "§3.1.9",
    },
    FieldKey {
        letter: 'Z',
        name: "transcription",
        doc: "Transcription notes — who digitised the tune and any related remarks.",
        section: "§3.1.10",
    },
    FieldKey {
        letter: 'N',
        name: "notes",
        doc: "Free-text annotations about the tune.",
        section: "§3.1.11",
    },
    FieldKey {
        letter: 'G',
        name: "group",
        doc: "Grouping information used by some indexing software.",
        section: "§3.1.12",
    },
    FieldKey {
        letter: 'H',
        name: "history",
        doc: "The history or background of the tune; may span several lines.",
        section: "§3.1.13",
    },
    FieldKey {
        letter: 'K',
        name: "key",
        doc: "The key signature, e.g. `K:C`, `K:Gmaj`, `K:Ddor`. The `K:` line ends the tune header.",
        section: "§3.1.14",
    },
    FieldKey {
        letter: 'R',
        name: "rhythm",
        doc: "The rhythm or dance type, e.g. `R:reel`, `R:jig`.",
        section: "§3.1.15",
    },
    FieldKey {
        letter: 'B',
        name: "book",
        doc: "The book or collection the tune was published in.",
        section: "§3.1.16",
    },
    FieldKey {
        letter: 'D',
        name: "discography",
        doc: "A recording on which the tune appears.",
        section: "§3.1.17",
    },
    FieldKey {
        letter: 'F',
        name: "file URL",
        doc: "A URL or file reference for the source of the tune.",
        section: "§3.1.18",
    },
    FieldKey {
        letter: 'S',
        name: "source",
        doc: "Where the tune was collected from (a person, recording, or manuscript).",
        section: "§3.1.19",
    },
    FieldKey {
        letter: 'I',
        name: "instruction",
        doc: "A processing instruction / stylesheet directive, e.g. `I:linebreak $`.",
        section: "§3.1.20",
    },
    FieldKey {
        letter: 'V',
        name: "voice",
        doc: "Defines or selects a voice, e.g. `V:1 clef=treble name=\"Flute\"`.",
        section: "§4.1",
    },
    FieldKey {
        letter: 'W',
        name: "words (after tune)",
        doc: "Lyrics printed after the tune (capital W), as opposed to aligned `w:` lines.",
        section: "§3.1.21",
    },
    FieldKey {
        letter: 'w',
        name: "words (aligned)",
        doc: "Lyrics aligned under the preceding music line, syllable by syllable.",
        section: "§4.16",
    },
    FieldKey {
        letter: 'm',
        name: "macro",
        doc: "Defines a macro that expands within the tune body.",
        section: "§3.1.22",
    },
    FieldKey {
        letter: 'r',
        name: "remark",
        doc: "An inline remark/comment field, ignored by typesetters.",
        section: "§3.1.23",
    },
    FieldKey {
        letter: 's',
        name: "symbol line",
        doc: "A line of decoration symbols aligned under the preceding music line.",
        section: "§4.17",
    },
];

/// Look up the field entry for a letter, if it is a recognised ABC field.
pub fn field_key(letter: char) -> Option<&'static FieldKey> {
    FIELD_KEYS.iter().find(|field| field.letter == letter)
}

/// One ABC decoration: its canonical name, the meaning shown on hover, and an
/// optional single-character shorthand (ABC 2.1 §4.14) that also produces it.
#[derive(Debug, Clone, Copy)]
pub struct Decoration {
    /// The canonical decoration name as written between `!`/`+` delimiters
    /// (e.g. `trill`, `staccato`, `crescendo(`).
    pub name: &'static str,
    /// A one-line description of what the decoration means.
    pub doc: &'static str,
    /// The single-char shorthand that is equivalent, if any (e.g. `T` for trill).
    pub shorthand: Option<char>,
}

impl Decoration {
    /// The Markdown documentation body shown in hover / completion detail.
    pub fn markdown(&self) -> String {
        let shorthand = match self.shorthand {
            Some(symbol) => format!(" (shorthand `{symbol}`)"),
            None => String::new(),
        };
        format!(
            "**`!{name}!`**{shorthand} — {doc}\n\nABC 2.1 §4.14 decoration\n\n[ABC 2.1 standard]({url})",
            name = self.name,
            shorthand = shorthand,
            doc = self.doc,
            url = ABC_SPEC_URL,
        )
    }
}

/// The decorations croma maps to MusicXML: exactly the names in
/// `croma_core::musicxml::DECORATION_NAMES`, with a description and the §4.14
/// single-char shorthand where one exists. Names are the canonical spelling the
/// parser stores. (Kept in a single flat list so completion can offer them all.)
pub const DECORATIONS: &[Decoration] = &[
    // Articulations.
    Decoration {
        name: "staccato",
        doc: "Staccato dot — play the note short and detached. Also written `.`",
        shorthand: Some('.'),
    },
    Decoration {
        name: ".",
        doc: "Staccato dot, the `.` spelling of `!staccato!`.",
        shorthand: None,
    },
    Decoration {
        name: "accent",
        doc: "Accent (`>`) — emphasise the note.",
        shorthand: Some('L'),
    },
    Decoration {
        name: ">",
        doc: "Accent, the `>` spelling of `!accent!`.",
        shorthand: None,
    },
    Decoration {
        name: "emphasis",
        doc: "Emphasis — the same mark as `!accent!`.",
        shorthand: None,
    },
    Decoration {
        name: "tenuto",
        doc: "Tenuto — hold the note for its full value.",
        shorthand: None,
    },
    Decoration {
        name: "marcato",
        doc: "Marcato (strong accent) — a marked, forceful attack.",
        shorthand: None,
    },
    Decoration {
        name: "wedge",
        doc: "Staccatissimo — very short and detached.",
        shorthand: None,
    },
    Decoration {
        name: "breath",
        doc: "Breath mark — a short break between notes.",
        shorthand: None,
    },
    Decoration {
        name: "caesura",
        doc: "Caesura — a full break (railroad tracks) after the note.",
        shorthand: None,
    },
    Decoration {
        name: "detached-legato",
        doc: "Detached legato (portato) — tenuto and staccato together.",
        shorthand: None,
    },
    Decoration {
        name: "falloff",
        doc: "Fall-off — the pitch drops away after the note (jazz).",
        shorthand: None,
    },
    Decoration {
        name: "doit",
        doc: "Doit — the pitch scoops upward after the note (jazz).",
        shorthand: None,
    },
    Decoration {
        name: "slide",
        doc: "Slide (scoop) into the note.",
        shorthand: None,
    },
    // Fermata.
    Decoration {
        name: "fermata",
        doc: "Fermata — hold the note longer than its written value.",
        shorthand: Some('H'),
    },
    Decoration {
        name: "invertedfermata",
        doc: "Inverted fermata — a fermata printed below the note.",
        shorthand: None,
    },
    // Ornaments.
    Decoration {
        name: "trill",
        doc: "Trill — rapidly alternate the note with the one above.",
        shorthand: Some('T'),
    },
    Decoration {
        name: "mordent",
        doc: "Mordent (lower mordent) — a quick alternation with the note below.",
        shorthand: None,
    },
    Decoration {
        name: "lowermordent",
        doc: "Lower mordent — a quick alternation with the note below.",
        shorthand: Some('M'),
    },
    Decoration {
        name: "uppermordent",
        doc: "Upper mordent (pralltriller) — a quick alternation with the note above.",
        shorthand: Some('P'),
    },
    Decoration {
        name: "pralltriller",
        doc: "Pralltriller (upper mordent) — a quick alternation with the note above.",
        shorthand: None,
    },
    Decoration {
        name: "turn",
        doc: "Turn — a four-note ornament around the note (above, note, below, note).",
        shorthand: None,
    },
    Decoration {
        name: "invertedturn",
        doc: "Inverted turn — a turn that begins with the note below.",
        shorthand: None,
    },
    // Technical.
    Decoration {
        name: "upbow",
        doc: "Up-bow — bow the string upward.",
        shorthand: Some('u'),
    },
    Decoration {
        name: "downbow",
        doc: "Down-bow — bow the string downward.",
        shorthand: Some('v'),
    },
    Decoration {
        name: "open",
        doc: "Open string — play on the open string (no finger).",
        shorthand: None,
    },
    Decoration {
        name: "thumb",
        doc: "Thumb position — use the thumb (cello/string technique).",
        shorthand: None,
    },
    Decoration {
        name: "snap",
        doc: "Snap pizzicato — pluck the string so it snaps against the fingerboard.",
        shorthand: None,
    },
    Decoration {
        name: "plus",
        doc: "Left-hand pizzicato / stopped (the `+` glyph).",
        shorthand: None,
    },
    Decoration {
        name: "+",
        doc: "Left-hand pizzicato, the `+` spelling of `!plus!`.",
        shorthand: None,
    },
    Decoration {
        name: "arpeggio",
        doc: "Arpeggio — roll the notes of a chord.",
        shorthand: None,
    },
    // Fingerings 0–5.
    Decoration {
        name: "0",
        doc: "Fingering 0 (open / thumb).",
        shorthand: None,
    },
    Decoration {
        name: "1",
        doc: "Fingering 1.",
        shorthand: None,
    },
    Decoration {
        name: "2",
        doc: "Fingering 2.",
        shorthand: None,
    },
    Decoration {
        name: "3",
        doc: "Fingering 3.",
        shorthand: None,
    },
    Decoration {
        name: "4",
        doc: "Fingering 4.",
        shorthand: None,
    },
    Decoration {
        name: "5",
        doc: "Fingering 5.",
        shorthand: None,
    },
    // Dynamics.
    Decoration {
        name: "ppp",
        doc: "Dynamic — pianississimo (very, very soft).",
        shorthand: None,
    },
    Decoration {
        name: "pp",
        doc: "Dynamic — pianissimo (very soft).",
        shorthand: None,
    },
    Decoration {
        name: "p",
        doc: "Dynamic — piano (soft).",
        shorthand: None,
    },
    Decoration {
        name: "mp",
        doc: "Dynamic — mezzo-piano (moderately soft).",
        shorthand: None,
    },
    Decoration {
        name: "mf",
        doc: "Dynamic — mezzo-forte (moderately loud).",
        shorthand: None,
    },
    Decoration {
        name: "f",
        doc: "Dynamic — forte (loud).",
        shorthand: None,
    },
    Decoration {
        name: "ff",
        doc: "Dynamic — fortissimo (very loud).",
        shorthand: None,
    },
    Decoration {
        name: "fff",
        doc: "Dynamic — fortississimo (very, very loud).",
        shorthand: None,
    },
    Decoration {
        name: "sfz",
        doc: "Dynamic — sforzando (a sudden strong accent).",
        shorthand: None,
    },
    Decoration {
        name: "pppppp",
        doc: "Pianississississimo — the softest dynamic croma maps.",
        shorthand: None,
    },
    Decoration {
        name: "ppppp",
        doc: "Pianissississimo — softer than `pppp`.",
        shorthand: None,
    },
    Decoration {
        name: "pppp",
        doc: "Pianississimo — softer than `ppp`.",
        shorthand: None,
    },
    Decoration {
        name: "ffff",
        doc: "Fortississimo — louder than `fff`.",
        shorthand: None,
    },
    Decoration {
        name: "fffff",
        doc: "Fortissississimo — louder than `ffff`.",
        shorthand: None,
    },
    Decoration {
        name: "ffffff",
        doc: "Fortississississimo — the loudest dynamic croma maps.",
        shorthand: None,
    },
    Decoration {
        name: "sf",
        doc: "Sforzando — a sudden strong accent.",
        shorthand: None,
    },
    Decoration {
        name: "sfp",
        doc: "Sforzando-piano — a strong accent, then soft.",
        shorthand: None,
    },
    Decoration {
        name: "sfpp",
        doc: "Sforzando-pianissimo — a strong accent, then very soft.",
        shorthand: None,
    },
    Decoration {
        name: "fp",
        doc: "Forte-piano — loud, then immediately soft.",
        shorthand: None,
    },
    Decoration {
        name: "rf",
        doc: "Rinforzando — a sudden reinforcement.",
        shorthand: None,
    },
    Decoration {
        name: "rfz",
        doc: "Rinforzando — a sudden reinforcement.",
        shorthand: None,
    },
    Decoration {
        name: "sffz",
        doc: "Sforzatissimo — a stronger sforzando.",
        shorthand: None,
    },
    Decoration {
        name: "fz",
        doc: "Forzando — a forced accent.",
        shorthand: None,
    },
    Decoration {
        name: "n",
        doc: "Niente — fade to nothing.",
        shorthand: None,
    },
    Decoration {
        name: "pf",
        doc: "Piano-forte — soft, then loud.",
        shorthand: None,
    },
    Decoration {
        name: "sfzp",
        doc: "Sforzando-piano — a strong accent, then soft.",
        shorthand: None,
    },
    // Directions.
    Decoration {
        name: "coda",
        doc: "Coda sign — marks a coda section.",
        shorthand: Some('O'),
    },
    Decoration {
        name: "segno",
        doc: "Segno sign — the point a D.S. returns to.",
        shorthand: Some('S'),
    },
    // Hairpins (crescendo / diminuendo wedges).
    Decoration {
        name: "crescendo(",
        doc: "Start of a crescendo hairpin (grow louder). Close with `!crescendo)!`.",
        shorthand: None,
    },
    Decoration {
        name: "<(",
        doc: "Crescendo hairpin start, the `<(` spelling of `!crescendo(!`.",
        shorthand: None,
    },
    Decoration {
        name: "crescendo)",
        doc: "End of a crescendo hairpin.",
        shorthand: None,
    },
    Decoration {
        name: "<)",
        doc: "Crescendo hairpin end, the `<)` spelling of `!crescendo)!`.",
        shorthand: None,
    },
    Decoration {
        name: "diminuendo(",
        doc: "Start of a diminuendo hairpin (grow softer). Close with `!diminuendo)!`.",
        shorthand: None,
    },
    Decoration {
        name: ">(",
        doc: "Diminuendo hairpin start, the `>(` spelling of `!diminuendo(!`.",
        shorthand: None,
    },
    Decoration {
        name: "diminuendo)",
        doc: "End of a diminuendo hairpin.",
        shorthand: None,
    },
    Decoration {
        name: ">)",
        doc: "Diminuendo hairpin end, the `>)` spelling of `!diminuendo)!`.",
        shorthand: None,
    },
    // Pedal, octave lines, dashes and brackets.
    Decoration {
        name: "ped",
        doc: "Pedal down, printed as Ped. Release with `!ped-up!`.",
        shorthand: None,
    },
    Decoration {
        name: "ped-up",
        doc: "Pedal up (*), at this note.",
        shorthand: None,
    },
    Decoration {
        name: "ped(",
        doc: "Start of a pedal line. Close with `!ped)!`.",
        shorthand: None,
    },
    Decoration {
        name: "ped-change",
        doc: "Pedal up and down again on a pedal line.",
        shorthand: None,
    },
    Decoration {
        name: "ped)",
        doc: "End of a pedal line, after this note.",
        shorthand: None,
    },
    Decoration {
        name: "8va(",
        doc: "Start of an 8va line: the notes, written at the pitch that sounds, an octave higher than printed. Close with `!8va)!`.",
        shorthand: None,
    },
    Decoration {
        name: "8va)",
        doc: "End of an 8va line, after this note.",
        shorthand: None,
    },
    Decoration {
        name: "8vb(",
        doc: "Start of an 8vb line: the notes, written at the pitch that sounds, an octave lower than printed. Close with `!8vb)!`.",
        shorthand: None,
    },
    Decoration {
        name: "8vb)",
        doc: "End of an 8vb line, after this note.",
        shorthand: None,
    },
    Decoration {
        name: "15ma(",
        doc: "Start of a 15ma line: the notes, written at the pitch that sounds, two octaves higher than printed. Close with `!15ma)!`.",
        shorthand: None,
    },
    Decoration {
        name: "15ma)",
        doc: "End of a 15ma line, after this note.",
        shorthand: None,
    },
    Decoration {
        name: "15mb(",
        doc: "Start of a 15mb line: the notes, written at the pitch that sounds, two octaves lower than printed. Close with `!15mb)!`.",
        shorthand: None,
    },
    Decoration {
        name: "15mb)",
        doc: "End of a 15mb line, after this note.",
        shorthand: None,
    },
    Decoration {
        name: "22ma(",
        doc: "Start of a 22ma line: the notes, written at the pitch that sounds, three octaves higher than printed. Close with `!22ma)!`.",
        shorthand: None,
    },
    Decoration {
        name: "22ma)",
        doc: "End of a 22ma line, after this note.",
        shorthand: None,
    },
    Decoration {
        name: "22mb(",
        doc: "Start of a 22mb line: the notes, written at the pitch that sounds, three octaves lower than printed. Close with `!22mb)!`.",
        shorthand: None,
    },
    Decoration {
        name: "22mb)",
        doc: "End of a 22mb line, after this note.",
        shorthand: None,
    },
    Decoration {
        name: "dashes(",
        doc: "Start of a dashed line, as after cresc. Close with `!dashes)!`.",
        shorthand: None,
    },
    Decoration {
        name: "dashes)",
        doc: "End of a dashed line, after this note.",
        shorthand: None,
    },
    Decoration {
        name: "bracket(",
        doc: "Start of a bracket over the music. Close with `!bracket)!`.",
        shorthand: None,
    },
    Decoration {
        name: "bracket)",
        doc: "End of a bracket, after this note.",
        shorthand: None,
    },
    // The Irish roll: recognised shorthand `~`, normalised to `roll`.
    Decoration {
        name: "roll",
        doc: "Roll (Irish ornament, `~`) — a gracing turn around the note.",
        shorthand: Some('~'),
    },
];

/// Look up a decoration by its canonical name (the text between `!`/`+`).
pub fn decoration(name: &str) -> Option<&'static Decoration> {
    DECORATIONS
        .iter()
        .find(|decoration| decoration.name == name)
}

/// Look up the decoration a recognised single-char shorthand expands to (ABC 2.1
/// §4.14), e.g. `T` → trill, `~` → roll. Mirrors
/// `croma_core::parse::music::shorthand_canonical_name`.
pub fn decoration_for_shorthand(symbol: char) -> Option<&'static Decoration> {
    DECORATIONS
        .iter()
        .find(|decoration| decoration.shorthand == Some(symbol))
}

#[cfg(test)]
#[path = "tables_tests.rs"]
mod tests;
