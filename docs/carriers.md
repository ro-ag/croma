# croma private carriers (`[I:cr …]` / `%%cr …`)

croma round-trips MusicXML through ABC: `MusicXML → ABC → MusicXML`. ABC 2.1 cannot
natively express every MusicXML fact (per-note instrument switches, functional
`<harmony>` text, `<forward>`/`<backup>` cursor moves, wide tuplets, …). Rather than
drop those facts, croma stores them in **namespaced carriers** that travel inside the
ABC text and are re-applied on the way back to MusicXML.

A carrier is *not* a comment that humans read — it is a structured, machine-owned
annotation in croma's own namespace: `cr <code>`, or the older `croma-<name>`. Every other ABC tool ignores it (see
[§7](#7-compatibility-other-tools-ignore-carriers)), so the ABC stays playable in
abc2midi / abcm2ps / abcjs while croma keeps full fidelity.

## 1. The two vehicles

| Vehicle | Form | Anchored to | Use for |
|---|---|---|---|
| **inline instruction** | `[I:cr <code> k=v …]` | a position in the music stream (the following note / chord / barline / `[M:]` / `[K:]`) | per-note and per-measure facts |
| **header directive** | `%%cr <code> …` | a voice or the score | score/voice-level facts (e.g. the instrument list) |

Inline is the default and the one to reach for: it rides *with* the construct it
annotates, so it survives editing the surrounding music. A header directive is only
right when the fact is genuinely score/voice-scoped, not tied to one note.

Two carriers are special: `croma-musicxml-instrument` (`in`) is header-only; `croma-time-symbol` (`ts`)
is **both** (a whole-line form before the header `M:`, and an inline form before a
mid-tune `[M:]`).

## 2. Syntax

```
[I:cr <code> field=value field2="value with spaces" field3-hex=<utf8-hex>]
%%cr <code> field=value …
```

- **Name** — a two- or three-letter code ([§3](#3-spelling-icr-code-)) for a long name:
  `croma-` prefix + lowercase-kebab. Group MusicXML-origin carriers under
  `croma-musicxml-*` when the name would otherwise be ambiguous.
- **Fields** — `key=value`, space-separated. A value containing spaces is double-quoted;
  `\` and `"` inside are backslash-escaped (`abc_carrier_quoted` in `to_abc.rs`).
- **Boolean carriers** carry no fields — the bare name *is* the flag (e.g.
  `[I:cr mf]`, `[I:cr ag]`, `[I:cr kr]`).
- **Numeric/rational** values are plain (`actual=11`) or split into `n=`/`d=` integer
  pairs for fractions (`[I:cr sb n=3 d=8]`).
- Parsers accept a few **aliases** for robustness (e.g. `n` / `number` / `label`;
  `actual` / `actual-notes` / `a`) but emit the canonical short spelling.

## 3. Spelling (`[I:cr <code> …]`)

Every carrier has a short code, and croma only ever **writes** the short form:
`[I:cr <code> …]` inline, `I:cr <code> …` or `%%cr <code> …` on a line of its own.
The long `[I:croma-<name> …]` / `%%croma-<name> …` spelling is still **read**, with a
one-time-per-kind deprecation warning (`abc.lower.deprecated_carrier_spelling`), until
croma 2.0; plain `croma fmt` (no flag needed) rewrites any long spelling it finds.

A code is short by design, so `croma read --format abc --legend` and
`croma musicxml2abc --legend` prefix the ABC with a `%`-comment legend block naming
the codes that tune actually uses — the block is dropped when the tune carries none.
The legend is a comment: every other ABC tool ignores it, and croma reads the file
identically with or without it.

The registry is closed — only these 23 codes exist:

| Code | Long name | Fields |
|---|---|---|
| `dp` | `croma-direction-placement` | `dp=<a\|b>` (`a`=above, `b`=below) |
| `ht` | `croma-harmony-text` | `ht text="…"` or `ht text-hex=…` |
| `htx` | `croma-harmony-text` | `htx` (the textless flag; no fields) |
| `le` | `croma-lyric-extend` | `le=<verse>` |
| `mr` | `croma-meter-restatement` | `mr` (flag; no fields) |
| `kr` | `croma-key-restatement` | `kr` (flag; no fields) |
| `ec` | `croma-ending-close` | `ec t=<s\|d> l=<l\|r> n="…"` (`t`: `s`=stop, `d`=discontinue; `l`: `l`=left, `r`=right) |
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

One more private spelling is a decoration, not an `[I:]` field, because it belongs to
the note it stands before: `!cr-td-yes!` says how a tuplet's bracket is drawn, and
`!cr-td-yes-a3-eighth-0-n2-eighth-0!` adds the numbers MusicXML shows for it. It was
written `!musicxml-tuplet-detail-v1-byes!` before 1.5; that is still read, and
`croma fmt` rewrites it.

The first eight rows also shorten the fields; there the two spellings differ in more
than the name:

```
[I:cr dp=a]!p!C              ==  [I:croma-direction-placement placement=above]!p!C
[I:cr ht text="dim"]"Bdim"B  ==  [I:croma-harmony-text text="dim"]"Bdim"B
[I:cr htx]"C"C               ==  [I:croma-harmony-text textless=1]"C"C
[I:cr le=1]A2                ==  [I:croma-lyric-extend verse=1]A2
[I:cr mr] [M:4/4]            ==  [I:croma-meter-restatement] [M:4/4]
[I:cr kr] [K:F]              ==  [I:croma-key-restatement] [K:F]
[I:cr ec t=d l=r n="1,2"]    ==  [I:croma-ending-close type=discontinue location=right number="1,2"]
[I:cr mf]x4                  ==  [I:croma-musicxml-forward]x4
[I:cr mn n=0]                ==  [I:croma-measure-number n=0]
%%cr in id="P1-I1"           ==  %%croma-musicxml-instrument id="P1-I1"
```

Implementation: the code is a *spelling*, not a second semantics. `expand_compact_carrier`
/ `compact_code_for_long` (`crates/croma-core/src/lower/carrier.rs`) rewrite a compact
value into the exact long-form string the `parse_*_instruction` functions
understand, so there is exactly one parser per carrier and the two
spellings cannot drift apart. `croma-fmt`'s migration
(`crates/croma-fmt/src/fixes.rs`) mirrors the same registry in the other direction; a
test compares that table with the catalogue below (see [§8](#8-adding-a-carrier-checklist)).

## 4. The `-hex=` rule for hostile characters

Inside an inline `[I:…]` field, three characters break the ABC tokenizer: `%` starts a
comment, `]` closes the field early, and raw control characters (newline, …) split the
line. When a value contains any of these, croma emits a **hex variant** of the field
instead:

```
text="John"        →  text-hex=4a6f686e          # value bytes as lowercase UTF-8 hex
clef="bass"        →  clef-hex=…                  # when the clef text is hostile
n="1 a"            →  n-hex=…                      # measure label with odd chars
```

Guard: `needs_hex_inline_carrier(text)` (true if the text contains `]`, `%`, or a
control char). Encode with `hex_utf8`; decode with `parse_croma_hex_utf8`. Carriers that
can hold free text use this: `croma-harmony-text` (`ht text-hex=…`),
`croma-lyric-duplicate`, `croma-tempo`, `croma-sound-tempo`, `croma-clef-cursor`,
`croma-measure-number`. (Header `%%` directives are line-level and do not need the
`]`/`%` escape, but a free-text value such as an instrument name still maps any control
character to a space — header names are single-line.)

## 5. The round-trip contract (three-sided — all or it is not lossless)

A carrier is only lossless if all three stages agree:

```
1. EMIT     model → ABC     to_abc.rs            writes  [I:cr <code> …]
2. APPLY    ABC   → model   lower/mod.rs         parses it back onto the model
3. RE-EMIT  model → XML     musicxml/*.rs        writes the original <element>
```

- **Emit** lives in `to_abc.rs` — one small `*_instruction(...)` builder per carrier,
  called from the note/chord/barline/header writer at the right position.
- **Apply** is dispatched from `apply_inline_field` (`lower/mod.rs`, the `'I'` arm) for
  inline carriers, or from the `%%`/score-directive path for headers. A compact
  `[I:cr <code> …]` value is expanded to its long form first (`carrier::expand_compact_carrier`),
  so every carrier still has exactly one `parse_<thing>_instruction(...)` that
  `strip_prefix("croma-<name>")`s the value, whichever spelling was written. The parsed
  fact is usually staged in a `pending_musicxml_*` slot and **drained onto the next timed
  event** (see `lower/voice.rs`) — including a parallel drain on the chord path so a
  carrier flushed before a chord lands on the chord head, not a later member.
- **Re-emit** lives in `musicxml/*.rs` (`note.rs`, `score.rs`, `attributes.rs`,
  `barline.rs`, `harmony.rs`, `lyric.rs`, `direction.rs`, `notation.rs`).

Adding or changing a carrier touches all three, plus the model field it rides on, plus a
TDD test, plus the gates in [§8](#8-adding-a-carrier-checklist).

## 6. Catalogue (22 carriers)

`grep <name> crates/croma-core/src` finds the emit / parse / re-emit sites for any row.
The long names below are still accepted on read (deprecated until 2.0).

### Instruments & chord symbols
| Carrier | Vehicle · scope | Carries | Example |
|---|---|---|---|
| `croma-musicxml-instrument` (code `in`) | `%%` · part | `<score-instrument>`+`<midi-instrument>` (id, name, channel/program/volume/pan/midi-unpitched) — incl. drum kits ABC can't express | `%%cr in id="P1-I1" name="Snare Drum" channel=10 midi-unpitched=39` |
| `croma-note-instrument` (code `ni`) | `[I:]` · note | per-note `<instrument id=…/>` reference (which declared instrument sounds this note) | `[I:cr ni id="P1-I1"]` |
| `croma-harmony-text` (code `ht`/`htx`) | `[I:]` · note | `<harmony><kind text=…>` provenance — `Textless` vs `Text(value)` vs (absent =) ABC-native | `[I:cr ht text="dim"]"Bdim"` |

### Lyrics
| Carrier | Vehicle · scope | Carries | Example |
|---|---|---|---|
| `croma-lyric-extend` (code `le`) | `[I:]` · note | the primary syllable's same-note `<extend/>` melisma flag (verse only) | `[I:cr le=1]` |
| `croma-lyric-duplicate` (code `ld`) | `[I:]` · note · **hex** | an extra same-note same-verse syllable `w:` can't spell (verse, text, optional `extend=1`) | `[I:cr ld verse=1 text="John"]` |

### Tempo
| Carrier | Vehicle · scope | Carries | Example |
|---|---|---|---|
| `croma-tempo` (code `tp`) | `[I:]` · voice · **hex** | a printed/sound tempo whose `<words>` text `Q:` can't hold (role, words, bpm + beat) | `[I:cr tp role=printed text-hex=… bpm=100 beat-n=1 beat-d=4]` |
| `croma-sound-tempo` (code `st`) | `[I:]` · voice · **hex** | a playback-only tempo (no printed metronome): bpm + reference beat | `[I:cr st bpm=80 beat-n=1 beat-d=4 text="80"]` |

### Directions
| Carrier | Vehicle · scope | Carries | Example |
|---|---|---|---|
| `croma-direction-placement` (code `dp`) | `[I:]` · decoration | `<direction placement=…>` for ABC decorations that emit MusicXML directions (dynamics, wedges, coda, segno) | `[I:cr dp=a]!p!` |

### Key & meter
| Carrier | Vehicle · scope | Carries | Example |
|---|---|---|---|
| `croma-initial-key` (code `ik`) | `[I:]` · voice | a per-voice initial `<key>` that the header `K:` can't encode (fifths + explicit accidentals) | `[I:cr ik fifths=0 accidentals=F:1,C:1]` |
| `croma-initial-meter` (code `im`) | `[I:]` · voice | a per-voice initial `<time>` (display string + common/cut symbol) the header `M:` can't encode | `[I:cr im display="2/2" symbol=cut]` |
| `croma-key-restatement` (code `kr`) | `[I:]` · voice | flag: the following `[K:]` is a redundant restatement that must survive ABC dedupe | `[I:cr kr] [K:F]` |
| `croma-meter-restatement` (code `mr`) | `[I:]` · voice | flag: the following `[M:]` is a redundant restatement that must survive ABC dedupe | `[I:cr mr] [M:4/4]` |
| `croma-time-symbol` (code `ts`) | `%%`+`[I:]` · score/measure | `<time symbol="common\|cut">` when the `M:` display is numeric (not `C`/`C\|`) | `[I:cr ts symbol=cut]` |

### Cursor & structure
| Carrier | Vehicle · scope | Carries | Example |
|---|---|---|---|
| `croma-musicxml-forward` (code `mf`) | `[I:]` · note | flag: re-emit `<forward>` (silent cursor advance) for this invisible-rest gap, not a `<rest>` | `[I:cr mf]` |
| `croma-musicxml-sequence-backup` (code `sb`) | `[I:]` · voice | the explicit `<backup>` duration between two voice sequences in a measure | `[I:cr sb n=3 d=8]` |
| `croma-musicxml-tuplet` (code `tu`) | `[I:]` · note | a tuplet whose `actual_notes` is outside ABC's `(p:q:r` range (2..=9): id, actual, normal, role | `[I:cr tu id=1 actual=11 normal=8 role=start]` |
| `croma-after-grace` (code `ag`) | `[I:]` · note | flag: the following `{…}` grace group is an *after*-grace bound to the preceding note | `[I:cr ag]{de}` |
| `croma-clef-cursor` (code `cc`) | `[I:]` · note · **hex** | a mid-tune `<clef>` wrapped in `<backup>`/`<forward>` (clef text + back/pre-back durations) | `[I:cr cc clef="bass" back-n=1 back-d=4]` |
| `croma-barline-style` (code `bs`) | `[I:]` · measure | a dashed barline (`<bar-style>dashed</bar-style>`) — ABC has no glyph | `[I:cr bs style=dashed]` |
| `croma-measure-number` (code `mn`) | `[I:]` · measure · **hex** | a `<measure number=…>` that differs from croma's canonical 1-based index (pickup `0`, labels) | `[I:cr mn n=0]` |
| `croma-ending-close` (code `ec`) | `[I:]` · measure | an explicit volta-bracket close (`<ending type="stop\|discontinue">` + side + numbers) | `[I:cr ec t=d l=r n="1,2"]` |
| `croma-xvoice-slur` (code `xs`) | `[I:]` · note | one end of a slur that does not pair within its own `V:` stream — a `<slur>` reaching into/out of another voice, which `(`/`)` cannot span: a shared `pair=` re-pairs the two ends across voices, `role=start\|stop` is which end | `[I:cr xs pair=7 role=start]` |

> Not a carrier: `croma-fmt` is the name of the formatter crate (`crates/croma-fmt`),
> not an ABC token. A few facts also ride encoded in a **decoration name** rather than an
> `[I:]` field (e.g. tremolo `!musicxml-tremolo-start-2!`, whose `-tm-a-n` suffix carries
> the time-modification ratio) — same idea, different vehicle; see `musicxml/notation.rs`.

## 7. Compatibility (other tools ignore carriers)

The private namespace is what buys compatibility:

- **Inline `[I:cr …]` / `[I:croma-…]`** — ABC 2.1 §3.1.2 defines `I:` as the instruction
  field and says a reader ignores instructions it does not recognise. abc2midi /
  abcm2ps / abcjs skip an unknown `I:` instruction, compact or long. The carrier
  therefore renders/plays as nothing in other tools; the music around it is untouched.
- **Header `%%cr …` / `%%croma-…`** — ABC 2.1 §11 calls `%%` lines stylesheet directives and lets a
  reader ignore unrecognised ones (a non-directive-aware tool treats the `%`-leading line
  as a comment outright).

So the file stays a valid, playable ABC tune everywhere; only croma reads the carriers.

**croma-vs-croma forward compatibility is *not* automatic.** An inline `[I:cr <code>]` (or
`[I:croma-*]`) that the current croma does not recognise falls through
`apply_inline_field` (`lower/mod.rs`, the `'I'` arm tail) and is **dropped with an
`abc.field.inline_ignored` diagnostic** — it is *not* preserved verbatim. So an older
croma reading a tune written by a newer croma loses any newer carrier (and an older
croma that predates a code drops every `[I:cr …]` that uses it). If a future need requires cross-version preservation, that
would be a deliberate change (keep unknown `croma-*` instructions as an opaque preserved
directive), not the current behaviour.

If those forward-compatibility warnings — or the deprecated-long-spelling warning from
[§3](#3-spelling-icr-code-) — are expected noise in a workflow, library callers
can use `ParseOptions::suppress_croma_carrier_warnings()` (or
`ExportOptions::suppress_croma_carrier_warnings()`), and the CLI exposes the same
filter as `--silence-croma-carrier-warnings`. The filter applies to private
carrier names in **both** spellings — long `croma-*`, and compact, which the
lowerer reports as the namespace plus the attempted code (`[I:cr zz=1]` warns
about `` `cr zz` ``, not a bare `` `cr` ``, so two unknown codes stay
distinguishable) — and to croma-managed `%%MIDI` / `[I:MIDI]` playback
carriers. Ordinary unsupported directives still warn, including a directive
that merely starts with those letters (`[I:credits …]`) and a bare `[I:cr]`,
which carries no code and is not in the namespace.

## 8. Adding a carrier (checklist)

Only add a carrier for a **meaningful** construct ABC genuinely cannot express. Do *not*
carry degenerate/no-op source data (e.g. redundant net-zero cursor moves, dangling ties)
— dropping those is correct, and a carrier there would re-introduce noise. Never add a
generic "raw-XML blob" carrier to the default writer: it makes the round-trip metric green
while making the ABC un-editable (an editor can't touch the blob, and editing the notes
makes it stale).

Every new carrier gets a code, and croma writes only the code. The two registries
**must change together**: `croma_core::lower::carrier::COMPACT_CARRIERS`
(`crates/croma-core/src/lower/carrier.rs`, crate-private) and its mirror
`COMPACT_CARRIERS` in `crates/croma-fmt/src/fixes.rs` — the first drives what the
reader expands and the writer emits, the second drives what `croma fmt` migrates.

1. **Model** — add the field the carrier rides on (`EventAttachments`, `Voice`, `Measure`,
   `KeySignatureModel`, …).
2. **Reader** (`musicxml/read/`) — read the foreign `<element>` into that field.
3. **Emit** (`to_abc.rs`) — a `*_instruction(...)` builder; call it at the right writer
   position, in the short spelling; use the `-hex=` variant for any free-text field.
4. **Apply** (`lower/mod.rs`) — a `parse_<thing>_instruction(...)`; dispatch it in
   `apply_inline_field`'s `'I'` arm (or the header path); stage in a `pending_*` slot and
   **drain onto the next event on both the note and chord paths** (`lower/voice.rs`). Add
   the code to both registries.
5. **Re-emit** (`musicxml/`) — write the original `<element>` from the model field.
6. **Test** — a TDD round-trip test (see `musicxml/read/mod_tests.rs` `foreign_*` helpers
   and `musicxml/mod_tests.rs` export tests), and a sample payload for the code in
   `croma-fmt`'s `fixes_tests.rs`.
7. **Gates** — reader self-loop must stay at its recorded baseline (a handful of
   structural diffs over the 10k ABC corpus; croma-test tracks the current figure), fmt-lossless **0 not-idempotent / 0 notes-changed**,
   no new PDMX regression (uncapped record diff). A forward-writer change re-proves both
   corpus gates; a reader-only change only needs PDMX + the unit suite.

See also [`midi-directives.md`](midi-directives.md) for the related `%%MIDI`
preserve-verbatim + forward-translate policy, and
[`musicxml-reader.md`](musicxml-reader.md) for the reader pipeline.
</content>
