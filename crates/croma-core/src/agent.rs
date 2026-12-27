//! Agent help topics for croma's non-standard ABC notations (the
//! `[I:cr <code>]` / `%%cr <code>` carriers), plus the standard directives agents
//! routinely misuse (`%%score`). Exposed as data so a library user gets
//! the same knowledge the `croma agent` CLI prints, without taking on a JSON or
//! serde dependency — `croma-core` stays zero-dependency.
//!
//! [`docs/carriers.md`] is the canonical spec; these topics are its agent-facing
//! distillation, and a test asserts every carrier there has a topic so the two
//! cannot drift.

/// One agent help topic: a croma notation (or the `syntax` overview), with a
/// copy-paste ABC example in its [`body`](AgentTopic::body).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentTopic {
    /// Short, goal-oriented id (`xvoice-slur`), the primary lookup key.
    pub id: &'static str,
    /// Synonyms — the full `croma-<name>` carrier name and common phrasings.
    pub aliases: &'static [&'static str],
    /// Catalogue group, mirroring `docs/carriers.md` (`Basics`, `Lyrics`, …).
    pub category: &'static str,
    /// One-line description.
    pub summary: &'static str,
    /// The full agent-facing explanation (Markdown): what MusicXML fact it
    /// persists, the syntax, and a runnable ABC example.
    pub body: &'static str,
}

/// Every agent help topic, in catalogue order.
pub fn agent_topics() -> &'static [AgentTopic] {
    TOPICS
}

/// Find a topic by `id` or any alias, case-insensitively.
pub fn find_agent_topic(query: &str) -> Option<&'static AgentTopic> {
    let query = query.trim();
    TOPICS.iter().find(|topic| {
        topic.id.eq_ignore_ascii_case(query)
            || topic
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(query))
    })
}

static TOPICS: &[AgentTopic] = &[
    AgentTopic {
        id: r#"syntax"#,
        aliases: &[r#"carriers"#, r#"carrier"#, r#"annotations"#, r#"notation"#],
        category: r#"Basics"#,
        summary: r#"the carrier convention: the two vehicles, the short codes, key=value, the -hex= rule"#,
        body: r#"croma round-trips MusicXML through ABC. ABC 2.1 cannot natively express every MusicXML fact, so croma stores those facts in namespaced **carriers** that ride inside the ABC text and are re-applied on the way back to MusicXML. Every other ABC tool ignores them, so the file stays playable in abc2midi / abcm2ps / abcjs while croma keeps full fidelity.

Two vehicles:
- inline `[I:cr <code> k=v ...]` — anchored to the following note / chord / barline / `[M:]` / `[K:]`. The default; use it for per-note and per-measure facts.
- header `%%cr <code> ...` — anchored to a voice or the score. Use only for score/voice-level facts.

Fields are `key=value`, space-separated; double-quote a value with spaces (`name="Snare Drum"`). A boolean carrier carries no fields — the bare code is the flag (e.g. `[I:cr mf]`).

**Always write the short code.** croma does too. The old long spelling (`[I:croma-<name> ...]`, `%%croma-<name> ...`) still reads, with a one-time deprecation warning per kind, until croma 2.0, and `croma fmt` rewrites any it finds.

| Code | Long name | Fields |
|---|---|---|
| `dp` | `croma-direction-placement` | `dp=<a\|b>` (a=above, b=below) |
| `ht` | `croma-harmony-text` | `ht text="..."` or `ht text-hex=...` |
| `htx` | `croma-harmony-text` | `htx` (the textless flag; no fields) |
| `le` | `croma-lyric-extend` | `le=<verse>` |
| `mr` | `croma-meter-restatement` | `mr` (flag; no fields) |
| `kr` | `croma-key-restatement` | `kr` (flag; no fields) |
| `ec` | `croma-ending-close` | `ec t=<s\|d> l=<l\|r> n="..."` (`t`: `s`=stop, `d`=discontinue; `l`: `l`=left, `r`=right) |
| `mf` | `croma-musicxml-forward` | `mf` (flag; no fields) |
| `in` | `croma-musicxml-instrument` | as in the long form; always a `%%cr in …` line |
| `ni` | `croma-note-instrument` | as in the long form |
| `ld` | `croma-lyric-duplicate` | as in the long form |
| `tp` | `croma-tempo` | as in the long form |
| `st` | `croma-sound-tempo` | as in the long form |
| `ik` | `croma-initial-key` | as in the long form |
| `im` | `croma-initial-meter` | as in the long form |
| `ts` | `croma-time-symbol` | as in the long form |
| `sb` | `croma-musicxml-sequence-backup` | as in the long form |
| `tu` | `croma-musicxml-tuplet` | as in the long form |
| `ag` | `croma-after-grace` | `ag` (flag; no fields) |
| `cc` | `croma-clef-cursor` | as in the long form |
| `bs` | `croma-barline-style` | as in the long form |
| `mn` | `croma-measure-number` | as in the long form |
| `xs` | `croma-xvoice-slur` | as in the long form |

Run `croma agent <topic>` for each one's syntax.

The `-hex=` rule: inside an inline `[I:...]`, the characters `]`, `%`, and raw control characters break the ABC tokenizer. When a free-text value contains one, croma emits a hex variant of the field instead — `text="John"` becomes `text-hex=4a6f686e` (the UTF-8 bytes as lowercase hex). Header `%%` lines are line-level and do not need it.

Run `croma agent <topic>` for any specific notation, then `croma xml file.abc` to confirm it persisted."#,
    },
    AgentTopic {
        id: r#"score"#,
        aliases: &[
            r#"%%score"#,
            r#"grouping"#,
            r#"staves"#,
            r#"%%staves"#,
            r#"staff-grouping"#,
        ],
        category: r#"Basics"#,
        summary: r#"%%score staff grouping: ( ) overlay one staff, { } grand staff, [ ]/bare one part each"#,
        body: r#"`%%score` (synonym: `%%staves`) is standard ABC, not a croma carrier — documented here because agents routinely misuse it. It lays voices out into MusicXML parts and staves:

- bare voices and `[ ]` brackets: ONE single-staff part per voice, in directive order (`[ ]` only draws a visual bracket over the group);
- `( )` merges its voices onto ONE staff of one part — overlay streams sharing a staff (divisi, e.g. soprano + alto on one staff). NOT for separate instruments: two instruments in `( )` end up crammed onto a single crowded staff;
- `{ }` is a piano-style grand staff — ONE part with a separate staff per member — ONLY when every member is a staff of the same voice (`Piano`, `Piano#2`: croma's `#N` staff-continuation naming). Braced voices with distinct ids (`{RH LH}`) do NOT merge — each stays its own single-staff part and the brace is visual grouping only. Never brace unrelated instruments just to group them;
- a voice the directive does not mention is appended as its own single-staff part; with no directive at all, every voice is its own single-staff part. If several `%%score` lines name voices, the last one wins.

Example — five single-staff instruments plus one piano grand staff:
```
%%score Lead Arp Pad Kick Bass {Piano Piano#2}
V:Piano
E F G A |
V:Piano#2 clef=bass
C, C, G, G, |
```
Verify: `croma xml f.abc | grep -cE '<part id|<staves'` (here: six `<part id`, one `<staves>2`)"#,
    },
    AgentTopic {
        id: r#"part-instrument"#,
        aliases: &[
            r#"croma-musicxml-instrument"#,
            r#"in"#,
            r#"instrument-def"#,
            r#"midi-instrument"#,
            r#"drum-kit"#,
        ],
        category: r#"Instruments & chord symbols"#,
        summary: r#"a part's declared instrument (name, MIDI channel/program/volume/pan), incl. drum kits"#,
        body: r#"Persists a part's `<score-instrument>` + `<midi-instrument>` — id, name, and MIDI channel/program/volume/pan/midi-unpitched, including percussion kits ABC cannot name.

Vehicle: header `%%croma-musicxml-instrument` (one per declared instrument), placed under the voice's `V:` line.

Example:
```
V:P1
%%cr in id="P1-I1" name="Snare Drum" channel=10 midi-unpitched=39
```
Verify: `croma xml f.abc | grep -E '<score-instrument|<midi-instrument'`"#,
    },
    AgentTopic {
        id: r#"note-instrument"#,
        aliases: &[
            r#"croma-note-instrument"#,
            r#"ni"#,
            r#"per-note-instrument"#,
        ],
        category: r#"Instruments & chord symbols"#,
        summary: r#"which declared instrument sounds a single note"#,
        body: r#"Persists a per-note `<instrument id=.../>` reference — which of the part's declared instruments sounds this note (a multi-instrument part, e.g. a drum staff).

Vehicle: inline `[I:cr ni id="..."]` before the note.

Example: `[I:cr ni id="P1-I1"]C`

Pair it with `croma agent part-instrument`, which declares the ids.
Verify: `croma xml f.abc | grep '<instrument '`"#,
    },
    AgentTopic {
        id: r#"harmony-text"#,
        aliases: &[
            r#"croma-harmony-text"#,
            r#"chord-symbol-text"#,
            r#"ht"#,
            r#"htx"#,
        ],
        category: r#"Instruments & chord symbols"#,
        summary: r#"the printed text/provenance of a chord symbol (<harmony><kind text=...>)"#,
        body: r#"Persists a chord symbol's `<harmony><kind text=...>` provenance: `Textless` (a kind with no printed text) vs `Text(value)` (an explicit printed quality) vs (carrier absent) an ABC-native chord whose text croma rebuilds from the chord string.

Vehicle: inline `[I:cr ht ...]` (code `ht` for text, `htx` for the textless flag) immediately before the quoted chord symbol. Free text uses the `-hex=` rule. The long spelling `[I:croma-harmony-text ...]` still reads (deprecated until croma 2.0; `croma fmt` migrates it automatically).

Examples:
```
[I:cr ht text="dim"]"Bdim"B
[I:cr htx]"C"C
```
Verify: `croma xml f.abc | grep -A2 '<harmony'`"#,
    },
    AgentTopic {
        id: r#"lyric-extend"#,
        aliases: &[r#"croma-lyric-extend"#, r#"melisma"#, r#"extend"#, r#"le"#],
        category: r#"Lyrics"#,
        summary: r#"a same-note melisma <extend/> on the primary syllable of a verse"#,
        body: r#"Persists the primary syllable's same-note `<extend/>` melisma flag for a verse — a syllable held with an extender that `w:` alone cannot mark on that note.

Vehicle: inline `[I:cr le=N]` (code `le`) before the note; `w:` still carries the syllable text. The long spelling `[I:croma-lyric-extend verse=N]` still reads (deprecated until croma 2.0; `croma fmt` migrates it automatically).

Example: `[I:cr le=1]A2`
Verify: `croma xml f.abc | grep '<extend'`"#,
    },
    AgentTopic {
        id: r#"lyric-duplicate"#,
        aliases: &[r#"croma-lyric-duplicate"#, r#"ld"#, r#"same-note-syllable"#],
        category: r#"Lyrics"#,
        summary: r#"an extra same-note, same-verse syllable that w: cannot spell (hex text)"#,
        body: r#"Persists an additional `<lyric>` syllable on the SAME note and SAME verse — two syllables on one note, which `w:` cannot express. Free text uses the `-hex=` rule.

Vehicle: inline `[I:cr ld verse=N text="..."]` (optional `extend=1`) before the note.

Example: `[I:cr ld verse=1 text="John"]C`
Verify: `croma xml f.abc | grep -c '<lyric'`"#,
    },
    AgentTopic {
        id: r#"tempo"#,
        aliases: &[r#"croma-tempo"#, r#"tp"#, r#"tempo-text"#],
        category: r#"Tempo"#,
        summary: r#"a printed tempo whose <words> text Q: cannot hold (hex text)"#,
        body: r#"Persists a printed/sound tempo whose `<words>` text the ABC `Q:` field cannot hold — role, words, bpm and reference beat. Free text uses the `-hex=` rule.

Vehicle: inline `[I:cr tp role=printed ...]` (voice-scoped).

Example: `[I:cr tp role=printed text-hex=416c6c6567726f bpm=100 beat-n=1 beat-d=4]`
Verify: `croma xml f.abc | grep -E '<metronome|<words'`"#,
    },
    AgentTopic {
        id: r#"sound-tempo"#,
        aliases: &[r#"croma-sound-tempo"#, r#"st"#, r#"playback-tempo"#],
        category: r#"Tempo"#,
        summary: r#"a playback-only tempo (<sound tempo>) with no printed metronome"#,
        body: r#"Persists a playback-only tempo — a MusicXML `<sound tempo=...>` with NO printed metronome — as bpm + reference beat, so the round trip does not print a metronome the source never showed.

Vehicle: inline `[I:cr st bpm=N beat-n=.. beat-d=.. text=".."]` (voice-scoped).

Example: `[I:cr st bpm=80 beat-n=1 beat-d=4 text="80"]`
Verify: `croma xml f.abc | grep '<sound tempo'`"#,
    },
    AgentTopic {
        id: r#"direction-placement"#,
        aliases: &[
            r#"croma-direction-placement"#,
            r#"dynamic-placement"#,
            r#"wedge-placement"#,
            r#"dp"#,
        ],
        category: r#"Directions"#,
        summary: r#"above/below placement for MusicXML direction decorations"#,
        body: r#"Persists a MusicXML `<direction placement=...>` on decorations that ABC spells as `!decor!`, including dynamics and hairpin wedges.

Vehicle: inline `[I:cr dp=<a|b>]` (code `dp`; `a`=above, `b`=below) immediately before the decoration. The long spelling `[I:croma-direction-placement placement=above|below]` still reads (deprecated until croma 2.0; `croma fmt` migrates it automatically).

Example: `[I:cr dp=a]!p!C`
Verify: `croma xml f.abc | grep '<direction placement'`"#,
    },
    AgentTopic {
        id: r#"initial-key"#,
        aliases: &[r#"croma-initial-key"#, r#"ik"#, r#"per-voice-key"#],
        category: r#"Key & meter"#,
        summary: r#"a per-voice initial <key> the header K: cannot encode"#,
        body: r#"Persists a per-voice initial `<key>` that differs from the score `K:` header — fifths plus explicit accidentals the header cannot encode for one voice.

Vehicle: inline `[I:cr ik fifths=N accidentals=STEP:ALTER,...]` at the start of the voice.

Example: `[I:cr ik fifths=0 accidentals=F:1,C:1]`
Verify: `croma xml f.abc | grep -A3 '<key'`"#,
    },
    AgentTopic {
        id: r#"initial-meter"#,
        aliases: &[r#"croma-initial-meter"#, r#"im"#, r#"per-voice-meter"#],
        category: r#"Key & meter"#,
        summary: r#"a per-voice initial <time> (display + common/cut symbol) the header M: cannot encode"#,
        body: r#"Persists a per-voice initial `<time>` — its display string and common/cut symbol — that differs from the score `M:` header (e.g. header `M:C|` but this part starts numeric `2/2`).

Vehicle: inline `[I:cr im display=".." symbol=common|cut]` at the start of the voice.

Example: `[I:cr im display="2/2" symbol=cut]`
Verify: `croma xml f.abc | grep -A3 '<time'`"#,
    },
    AgentTopic {
        id: r#"key-restatement"#,
        aliases: &[r#"croma-key-restatement"#, r#"redundant-key"#, r#"kr"#],
        category: r#"Key & meter"#,
        summary: r#"flag: the following [K:] is a redundant restatement that must survive ABC dedupe"#,
        body: r#"A flag marking the following inline `[K:]` as a redundant restatement of the already-effective key that must survive ABC's dedupe (the source restated `<key>` even though it was unchanged).

Vehicle: boolean inline `[I:cr kr]` (code `kr`) immediately before the `[K:]`. The long spelling `[I:croma-key-restatement]` still reads (deprecated until croma 2.0; `croma fmt` migrates it automatically).

Example: `[I:cr kr] [K:F]`
Verify: `croma xml f.abc | grep -c '<key'`"#,
    },
    AgentTopic {
        id: r#"meter-restatement"#,
        aliases: &[r#"croma-meter-restatement"#, r#"redundant-meter"#, r#"mr"#],
        category: r#"Key & meter"#,
        summary: r#"flag: the following [M:] is a redundant restatement that must survive ABC dedupe"#,
        body: r#"A flag marking the following inline `[M:]` as a redundant restatement of the already-effective meter that must survive ABC's dedupe.

Vehicle: boolean inline `[I:cr mr]` (code `mr`) immediately before the `[M:]`. The long spelling `[I:croma-meter-restatement]` still reads (deprecated until croma 2.0; `croma fmt` migrates it automatically).

Example: `[I:cr mr] [M:4/4]`
Verify: `croma xml f.abc | grep -c '<time'`"#,
    },
    AgentTopic {
        id: r#"time-symbol"#,
        aliases: &[r#"croma-time-symbol"#, r#"ts"#, r#"common-cut"#],
        category: r#"Key & meter"#,
        summary: r#"a <time symbol="common|cut"> when the M: display is numeric, not C / C|"#,
        body: r#"Persists `<time symbol="common|cut">` when the meter DISPLAY is numeric (not the ABC `C` / `C|` shorthand) — e.g. a 4/4 printed with the common-time glyph.

Vehicle: a whole-line `%%cr ts ...` before the header `M:`, or inline `[I:cr ts symbol=cut]` before a mid-tune `[M:]`.

Example: `[I:cr ts symbol=cut]`
Verify: `croma xml f.abc | grep '<time symbol'`"#,
    },
    AgentTopic {
        id: r#"forward"#,
        aliases: &[
            r#"croma-musicxml-forward"#,
            r#"invisible-rest-gap"#,
            r#"mf"#,
        ],
        category: r#"Cursor & structure"#,
        summary: r#"flag: re-emit <forward> (a silent cursor advance) for an invisible-rest gap, not a <rest>"#,
        body: r#"A flag telling croma to re-emit the following invisible-rest gap as a MusicXML `<forward>` (a silent cursor advance) rather than a `<note><rest>`.

Vehicle: boolean inline `[I:cr mf]` (code `mf`) before the invisible rest (`x`). The long spelling `[I:croma-musicxml-forward]` still reads (deprecated until croma 2.0; `croma fmt` migrates it automatically).

Example: `[I:cr mf]x4`
Verify: `croma xml f.abc | grep '<forward'`"#,
    },
    AgentTopic {
        id: r#"sequence-backup"#,
        aliases: &[r#"croma-musicxml-sequence-backup"#, r#"sb"#, r#"backup"#],
        category: r#"Cursor & structure"#,
        summary: r#"the explicit <backup> duration between two voice sequences in a measure"#,
        body: r#"Persists the explicit `<backup>` duration between two voice sequences in a measure when it overshoots the prior cursor — a backup ABC's voice model cannot otherwise spell.

Vehicle: inline `[I:cr sb n=NUM d=DEN]` on the first event of the later sequence (voice-scoped).

Example: `[I:cr sb n=3 d=8]`
Verify: `croma xml f.abc | grep '<backup'`"#,
    },
    AgentTopic {
        id: r#"wide-tuplet"#,
        aliases: &[r#"croma-musicxml-tuplet"#, r#"tu"#, r#"tuplet"#],
        category: r#"Cursor & structure"#,
        summary: r#"a tuplet whose actual_notes is outside ABC's (p:q:r range (2..=9)"#,
        body: r#"Persists a tuplet whose `actual_notes` is outside ABC's `(p:q:r` range (2..=9) — e.g. an 11:8 — as id, actual, normal and role, so the `<time-modification>` / `<tuplet>` survive.

Vehicle: inline `[I:cr tu id=N actual=A normal=B role=start|continue|stop]` on each member.

Example: `[I:cr tu id=1 actual=11 normal=8 role=start]C`
Verify: `croma xml f.abc | grep -A2 '<time-modification'`"#,
    },
    AgentTopic {
        id: r#"after-grace"#,
        aliases: &[r#"croma-after-grace"#, r#"ag"#, r#"trailing-grace"#],
        category: r#"Cursor & structure"#,
        summary: r#"flag: the following {...} grace group is an after-grace bound to the PRECEDING note"#,
        body: r#"A flag marking the following `{...}` grace group as an AFTER-grace bound to the preceding note (a trailing ornament), distinct from an ordinary leading grace.

Vehicle: boolean inline `[I:cr ag]` between the note and its trailing `{...}`.

Example: `C[I:cr ag]{de}`
Verify: `croma xml f.abc | grep '<grace'`"#,
    },
    AgentTopic {
        id: r#"clef-change"#,
        aliases: &[r#"croma-clef-cursor"#, r#"cc"#, r#"mid-tune-clef"#],
        category: r#"Cursor & structure"#,
        summary: r#"a mid-tune <clef> wrapped in <backup>/<forward> (clef text + cursor durations; hex)"#,
        body: r#"Persists a mid-tune `<clef>` that the source wrapped in `<backup>`/`<forward>` cursor moves — the clef text plus the back / pre-back durations. Clef text uses the `-hex=` rule when hostile.

Vehicle: inline `[I:cr cc clef=".." back-n=.. back-d=.. [pre-back-n=.. pre-back-d=..]]`.

Example: `[I:cr cc clef="bass" back-n=1 back-d=4]`
Verify: `croma xml f.abc | grep '<clef'`"#,
    },
    AgentTopic {
        id: r#"barline-style"#,
        aliases: &[r#"croma-barline-style"#, r#"bs"#, r#"dashed-barline"#],
        category: r#"Cursor & structure"#,
        summary: r#"a dashed barline (<bar-style>dashed</bar-style>) — ABC has no glyph"#,
        body: r#"Persists a barline style ABC has no glyph for — currently `dashed` (`<bar-style>dashed</bar-style>`).

Vehicle: inline `[I:cr bs style=dashed]` before the barline.

Example: `[I:cr bs style=dashed] |`
Verify: `croma xml f.abc | grep '<bar-style'`"#,
    },
    AgentTopic {
        id: r#"measure-number"#,
        aliases: &[r#"croma-measure-number"#, r#"mn"#, r#"pickup-number"#],
        category: r#"Cursor & structure"#,
        summary: r#"a <measure number=...> that differs from croma's canonical 1-based index (hex)"#,
        body: r#"Persists a `<measure number=...>` that differs from croma's canonical 1-based index — a pickup `0`, a repeated movement-local number, or a label like `X1`. Odd values use the `-hex=` rule.

Vehicle: inline `[I:cr mn n=...]` at the start of the measure.

Example: `[I:cr mn n=0]`
Verify: `croma xml f.abc | grep '<measure number'`"#,
    },
    AgentTopic {
        id: r#"ending-close"#,
        aliases: &[r#"croma-ending-close"#, r#"volta-close"#, r#"ec"#],
        category: r#"Cursor & structure"#,
        summary: r#"an explicit volta-bracket close (<ending type="stop|discontinue">)"#,
        body: r#"Persists an explicit volta-bracket close — `<ending type="stop|discontinue">` plus its side (location) and numbers — that ABC's repeat syntax does not spell on its own.

Vehicle: inline `[I:cr ec t=<s|d> l=<l|r> n="..."]` (code `ec`; `t`: s=stop, d=discontinue; `l`: l=left, r=right). The long spelling `[I:croma-ending-close type=stop|discontinue location=right number=".."]` still reads (deprecated until croma 2.0; `croma fmt` migrates it automatically).

Example: `[I:cr ec t=d l=r n="1,2"]`
Verify: `croma xml f.abc | grep '<ending'`"#,
    },
    AgentTopic {
        id: r#"xvoice-slur"#,
        aliases: &[
            r#"croma-xvoice-slur"#,
            r#"xs"#,
            r#"slur-across-voices"#,
            r#"cross-voice-slur"#,
        ],
        category: r#"Cursor & structure"#,
        summary: r#"a slur whose start and stop are in different voices"#,
        body: r#"A `<slur>` whose start and stop are in different voices cannot be spelled with ABC `(`/`)`, which pair within one `V:` stream. Carry each end instead.

Syntax: `[I:cr xs pair=N role=start|stop]` on the note at each end. `pair` is a shared id that re-pairs the two ends across voices; `role` says which end.

Example (slur from voice 1 into voice 2):
```
%%score (1 2)
V:1
[I:cr xs pair=1 role=start]C D E F |
V:2
[I:cr xs pair=1 role=stop]G A B z |
```
Becomes `<slur type="start"/>` on C (voice 1) and `<slur type="stop"/>` on G (voice 2).
Verify: `croma xml f.abc | grep '<slur'`"#,
    },
];

#[cfg(test)]
#[path = "agent_tests.rs"]
mod tests;
