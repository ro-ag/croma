# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.9.0] - 2026-12-30

### Changed

- `croma-core`: a rest among grace notes is a `GraceRestEvent`, with its length. It
  was a `RestEvent`.

### Fixed

- Rests among grace notes (`{z2c}`) keep their length, in MusicXML and back.
- `musicxml2abc` does not write an accidental again at the end of a tie over a bar
  line. It was printed there when the ABC went back to MusicXML.
- Notes in a grace group with a rest keep their length when read from MusicXML.
- `croma fmt` leaves a byte order mark that is not at the start of the file where
  it is.
- Grace notes after the last note of a tune are kept when no bar line follows,
  as with `!trill!A4{GA}` at the end. They were dropped with a warning, and
  `musicxml2abc` writes tunes that end this way.
- `musicxml2abc` and `write_abc` keep the bar line `[|`. It became `|`.
- A chord diagram on a symbol that is not a chord (`"NC"!frets-x32010!`) is
  reported. It was dropped without a warning.
- `ExportOptions::engrave`: an octave line that starts or ends on a `y` space
  turns the stems of the right notes.

## [1.8.0] - 2026-12-28

### Added

- Chord diagrams, from MusicXML (`<frame>`) to ABC and back: `!frets-x32010!` on
  the note of a chord symbol, from the lowest string to the highest, with the
  fingers after a slash (`!frets-133211/134211!`) and dashes between frets of two
  digits (`!frets-x-10-12-12-11-10!`). They were dropped without a warning.

## [1.7.0] - 2026-12-28

### Changed

- `analysis` and `croma analyze` number bars as a printed page does: a pickup is
  bar 0 and the first full bar is bar 1. `HarmonyAnalysis` has `pickup()`
  and `last_bar()`, and `has_pickup` tells it of a score.

### Fixed

- Chord symbols with an added or omitted degree (`Cadd9`, `C6/9`, `C9no3`), a
  minor chord with a major seventh (`Cmmaj7`) and the signs `°`, `ø` and `Δ` are
  exported as `<harmony>`. They were exported as plain text.
- `ExportOptions::engrave`: stems under an octave line point by where the notes
  are printed, not by the pitch that sounds.

## [1.6.0] - 2026-12-27

### Added

- Pedal marks, octave lines, dashes and brackets, from MusicXML to ABC and back:
  `!ped!` … `!ped-up!`, `!ped(!` … `!ped)!`, `!8va(!` … `!8va)!` (and `8vb`,
  `15ma`, `15mb`, `22ma`, `22mb`), `!dashes(!` … `!dashes)!` and `!bracket(!` …
  `!bracket)!`. They were dropped both ways. An end covers the note it is on, and
  notes under an octave line keep the pitch that sounds.
- Words set as a dynamic in MusicXML (`<other-dynamics>dolce`) are read as text
  under the staff. They were dropped.

### Fixed

- Chord symbols are no longer printed twice by engravers. The label of a
  `<harmony>` kind now holds only the quality (`m7`), not the whole symbol
  (`Am7`), which readers put after the root: "AAm7". Added degrees no longer
  print the word "add". Files with the old label still read, and a foreign
  label that ABC spells the same way no longer needs its carrier.

## [1.5.0] - 2026-12-27

### Added

- `croma_core::analysis`: facts about a lowered score that otherwise take
  reading and counting the whole text. `outline` gives bars, voices with their
  ranges and silent bars, meter, key and tempo changes, sections, repeats and
  passages that come back. `analyze_harmony` gives keys, chords with Roman
  numerals and inversions, and cadences, for all voices or some; readings that
  could go another way are marked, with the runner-up.
- `croma analyze [--bars A-B] [--voice ID]` prints both as compact text.

### Changed

- Every private carrier now has a short code, and croma writes only the short
  form: `[I:cr <code> …]`, or `%%cr in …` for a part's instruments. The new codes
  are `in`, `ni`, `ld`, `tp`, `st`, `ik`, `im`, `ts`, `sb`, `tu`, `ag`, `cc`, `bs`,
  `mn` and `xs`, and the `!musicxml-tuplet-detail-v1-…!` decoration is now
  `!cr-td-…!` (see `docs/carriers.md`). The long spelling is still read until 2.0,
  with a deprecation warning, and `croma fmt` rewrites it, now also on `I:` and
  `%%` lines. A croma that predates a code ignores carriers written with it.
- `croma fmt` rejects `--diagnostics` and `--warnings-as-errors`, which it used to
  accept and ignore.
- `carrier_migrations` (croma-fmt) lists only the migrations `format` makes.
- `ParsedTuneFields` has a new field, `dialect_changes`.

### Security

- `croma` and `croma-lsp` binaries are built with `serde_json` 1.0.157, which fixes
  RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.

### Fixed

- Reading ABC: every `+:` line continues its field; `I:linebreak !` is honoured;
  `I:decoration` applies from where it is written; `K:none` and `K:HP` accept
  modifiers; `["text" [CEG]` is an ending, not a chord; body `V:` lines accept clef
  names with a suffix such as `bass-8`; repeated `V:` definitions are merged;
  `%%score` accepts comments, `,` and `*`; slurs and dotted ties inside chords and
  grace groups are kept; standard header fields such as `S:` and `B:` no longer
  warn, while `M:4/0`, `L:1/0`, `C//2`, an empty chord and `:[2` now do; entity
  decoding takes linear time.
- Building the score: `M:2+3/8`; ties that check the sounding pitch; voice overlays
  that keep ties, meter changes and inline fields apart from the main voice;
  `"G"y` no longer uses up a tuplet slot; `K:Hp`, `[K:^F]` after `K:none`, and a mid-tune
  `Q:120` that follows `L:`; `[V:]` with `[I:MIDI]`; grace notes under `octave=` and
  octave clefs; lyrics after a continued `w:` and after a line with too many
  syllables; slurs that end on a rest; per-note instruments on chords; the clef of
  a voice first defined in the tune body. A `K:` without a tonic adds to a
  `K:exp`; `nm=` replaces an earlier `name=`; `%%begintext` blocks may have blank
  lines; `%%MIDI` between two `V:` lines of a voice belongs to it; accidentals and
  ties of overlay layers stop and carry at bar lines as the main voice's do; an
  unused voice `1` gives way to the first voice the tune names. Malformed header
  `M:` and `K:`, impossible ending numbers and text after a chord's last note are
  reported, and deeply nested chords and grace groups no longer overflow the stack.
- Harmony analysis: minor keys, sixth chords, suspended and incomplete chords, drum
  voices, and chord symbols written over the music.
- Writing ABC: mid-tune clef and octave changes, cross-voice slur pairs, dotted
  ties and slurs, unquoted `Q:` text, and `%`, quotes and line breaks in names and
  text all survive being read again, as do overlay chords, chords in tuplets,
  marks with a placement on chord notes, labels with brackets and invisible grace
  rests.
- Writing MusicXML: valid element order for grace chords and non-traditional
  keys; slur, tie and tuplet numbers stay within 1 to 16; one barline and one ending
  per side; ending lists such as `1,2,3`; characters XML cannot hold are removed;
  mid-tune tempos with unusual beats; playback-only tempos; directions on inner
  chord notes; `clef=none`; volume and pan in range; decorations and annotations of
  `s:` lines as such, not as words; a key or meter change that all voices of a part
  have, once; `<staff>` in `<harmony>`; tuplet numbers across bar
  lines; valid and unique ids; at most one `<tie>` of each type; octaves outside 0
  to 9 are moved into range with a warning. With `--engrave`, beams and stems follow
  mid-tune meter and clef changes, a part's own meter, and tremolos. Long scores are
  written in linear time.
- Reading MusicXML: changes of `<divisions>` persist and differ between parts; an
  unreasonable `<staves>` count is capped; parts whose only voice is not `1`; key and
  meter changes reach every voice; `<octave-change>`; repeats without a
  `<bar-style>`; tempo directions with a `<voice>`; nested tuplets; endings with
  text; keys without `<key-accidental>`; chord qualities such as `Dim`; elided
  syllables; meters that mix additive and plain parts; quadratic time on scores
  with many part groups, of which 256 are read; every `<notations>` of a note; clefs
  without a `<line>`; `<harmony>` and `<forward>` after a `<backup>`; chord degrees that
  read as part of the root (`F #11`); words beside a `<sound>` without a tempo.
- `croma fmt`: a comment after `\` stays a comment; a bare carriage return ends a line;
  a leading byte order mark is kept; every tune of a file is checked before an
  edit is kept.
- `croma-lsp`: edits past the end of a line keep its line break; positions on the first
  line count a byte order mark; hover explains the staccato dot; completion stays
  quiet in comments and field values.
- `croma analyze` and `croma dump` report a parse error once.
- Tree-sitter grammar: ties after a length (`C2-C`), quoted text at the start of a
  chord, escaped quotes, a last line without a line break, and CR line endings.

## [1.4.0] - 2026-10-19

### Fixed

- Inputs that crashed or hung croma (found by an audit of 1.3.0) now convert
  with a diagnostic: non-ASCII `K:` mode words
  (`K:Cmé`), huge `Q:` beat sums, extreme note lengths and broken rhythms,
  very fine unit lengths with voice overlays, and huge meter numerators under
  `--engrave`. A multi-measure rest above 10,000 measures (`Z4294967295`) used
  to hang; it is now capped with `abc.music.multirest.too_long`.
- Duration arithmetic is exact: a length, broken rhythm or tuplet whose result
  cannot be represented is ignored with `abc.music.duration_overflow` instead of
  silently becoming a different ratio, and a divisions value that would
  overflow is kept with `abc.music.divisions_overflow`.
- `croma-lsp` no longer exits when analysis panics: the request gets a `null`
  result, the document gets one `croma.lsp.internal_error` diagnostic, and the
  server keeps running.
- A bare `(5`, `(7` or `(9` tuplet in a compound meter (numerator a multiple of
  three above three, e.g. 6/8, 9/8, 12/8, 6/4) now means "in the time of 3"
  (ABC 2.1 §4.13); it was always 2.
- Note decorations written just before a bar line (`!caesura!|G`, also
  `detached-legato`, `falloff`, `doit`) reach the next note instead of being
  dropped.
- `--engrave` stem directions follow the clef actually written: an unknown clef
  name such as `clef=F` prints a treble clef and now gets treble stems.
- A hand-written `text-hex=` carrier can no longer put characters XML 1.0 cannot
  carry into the MusicXML output.
- Quoted field values keep backslash sequences other than `\\` and `\"` (such as
  the ABC 2.1 §8.2 mnemonic `\'e`) instead of dropping the backslash.
- MusicXML reader: two `<part-group>`s over the same parts and three-level
  nesting are kept in `%%score` (`[{P1 P2}]`, `[{[P1 P2] P3} P4]`); `<lyric>`
  numbers above 100 are dropped with `musicxml.read.lyric_number_out_of_range`
  instead of writing thousands of empty `w:` lines.
- `croma-lsp` hover and completion now cover every decoration the writer maps,
  including all 26 dynamics.

### Added

- ABC 2.1 §8.2 text strings are decoded: accent mnemonics (`\'e` → é, `\ss` →
  ß, the full §14.1 table plus the ABC 2.0 `\,c`/`\oa` spellings), named and
  numeric entities (`&eacute;`, `&#233;`, `&copy;`), fixed-width unicode
  (`\u00e9`, `\U000000e9`) and the `\\`, `\%`, `\&` escapes, in titles,
  composers, part names, tempo text, annotations, section labels, lyrics and
  `W:` words. The parsed source is untouched (the formatter and the LSP stay
  lossless). As §8.2 specifies, `\"` before a vowel or `y` is now the umlaut
  (`\"o` → ö); any other `\"` is still a literal quote. The ABC writer encodes
  text the same way, writing a quote inside quoted text as `&quot;`.
- `%%score`/`%%staves` brackets and braces that span two or more parts are
  written as MusicXML `<part-group>`, so grouping survives ABC → MusicXML →
  ABC.
- `croma_core::musicxml::DECORATION_NAMES`: every decoration name the MusicXML
  writer maps.

### Changed

- The `--engrave` rules (beam grouping, tuplet brackets, stem direction,
  multi-voice rests, slur and tie placement) were rewritten clean-room from
  published engraving references (mainly Gould, *Behind Bars*); the rules and
  their sources are in `docs/engraving/rules.md`. The previous implementation
  was a port of MuseScore's engraving code. `--engrave` output changes in about
  30% of corpus files, mostly beaming (in 2/4 a bar of four eighths is now one
  beam), and multi-voice rests now sit on the outer staff lines. The default
  export is unchanged.
- Parsing and lyric alignment are linear in the number of lines; tunes with
  thousands of `w:` lines were quadratic.
- crates.io publishing and binary releases run only after a fmt/clippy/test
  job passes on the tagged commit, and publishing runs only on a `v*` tag.
- The Zed extension pins the grammar to a commit reachable from `main`.

### Deprecated

- `CromaError::EmptyInput`, `MissingKey` and `NoMusic` were never constructed;
  those conditions arrive as `ParseFailed` with codes `abc.file.empty`,
  `abc.file.missing_k` and `abc.file.no_music`. They will be removed in 2.0.

### Documentation

- The README and crate docs state what 1.x does and does not promise for
  semver: the conversion entry points and option builders are stable; data
  types may gain fields and variants in minor releases.
- Corpus figures are restated against all 10,000 files (9,228 match abc2xml,
  707 adjudicated, 65 without music) and the benchmark headline numbers were
  re-measured.

## [1.3.0] - 2026-09-08

### Changed

- Round-trip carriers for the seven frequent kinds now use a compact spelling
  (`[I:cr dp=a]` instead of `[I:croma-direction-placement placement=above]`),
  cutting exported ABC by ~14% (measured 14.3% over a 60-file MusicXML corpus sample). The long spelling is still read — with a
  deprecation warning — until 2.0, and `croma fmt` migrates it automatically.
  An unrecognised compact carrier is reported by the code it attempted
  (`cr zz`, not a bare `cr`) and is silenced by
  `suppress_croma_carrier_warnings()` / `--silence-croma-carrier-warnings`, the
  same as an unrecognised `[I:croma-*]`.

### Added

- `croma read --legend` / `croma musicxml2abc --legend` prefix the ABC output
  with a comment block explaining the carrier codes it uses. ([#269])

[#269]: https://github.com/ro-ag/croma/pull/269

## [1.2.1] - 2026-07-31

### Added

- **`score` agent help topic.** `croma agent score` (aliases: `%%score`,
  `grouping`, `staves`, `%%staves`, `staff-grouping`) documents the `%%score` /
  `%%staves` staff-grouping semantics with a runnable example: `( )` overlays its
  voices on ONE staff of one part, `{ }` is a grand staff only when every member
  is a staff of the same voice (`Piano`, `Piano#2`), and `[ ]` / bare voices keep
  one single-staff part per voice — so LLM agents driving the dialect stop
  cramming separate instruments onto one staff or merging unrelated voices into a
  phantom keyboard part. ([#259], [#260])

### Changed

- **Dependency bumps.** `clap` 4.6.4, `serde` 1.0.229, `serde_json` 1.0.151, and
  `lsp-server` 0.10.0; the croma-lsp transport test is ported to `lsp-server`
  0.10's merged `Response::response_result` field. No library API changes.
  ([#261])

## [1.2.0] - 2026-07-08

### Added

- **Opt-in engraving export (`croma xml --engrave`).** A render-oriented MusicXML
  mode that emits computed engraving hints so downstream renderers no longer have to
  auto-beam or guess layout: beam grouping (`<beam>` with secondary sub-beams and
  partial-beam hooks), convention-default `<tuplet>` bracket (number-only for a
  fully-beamed tuplet), stem direction (`<stem>`), multi-voice rest placement
  (`<display-step>`/`<display-octave>`), and slur/tie placement. The rules are ported
  from MuseScore's engraving core. The default export stays byte-for-byte the
  round-trip form, and each hint is individually toggleable via
  `MusicXmlWriteOptions`. `croma-core` stays zero-dependency. ([#250], [#251])

## [1.1.4] - 2026-07-06

### Fixed

- **Vocal dynamics and hairpins default above lyrics.** Placement-less ABC
  dynamics and crescendo/diminuendo wedges now export above lyric-bearing parts,
  avoiding collisions with `<lyric>` text, while instrumental parts keep the
  existing below-staff default and explicit direction-placement carriers still
  win. ([#248])

## [1.1.3] - 2026-07-05

### Added

- **Direction placement carrier.** MusicXML-imported dynamics, wedges, coda, and
  segno marks now preserve their `placement` attribute through ABC via
  `[I:croma-direction-placement]`, so above/below annotations survive the
  `MusicXML -> ABC -> MusicXML` projection. ([#244])

### Fixed

- **Trailing wedge stops on spacers.** Hairpin stop directions that land after the
  last note now survive ABC projection on a zero-duration spacer, avoiding open
  hairpins and over-long Voice-lane wedges. ([#245])
- **Croma-emitted `%%MIDI` warning noise.** Carrier-warning suppression now also
  covers croma's own `%%MIDI` program/control/channel/transpose directives, plus
  inline `[I:MIDI=...]` spelling, so MusicXML-imported scores do not re-warn on
  round-trip parse when callers opt into carrier suppression. ([#246])

[1.2.1]: https://github.com/ro-ag/croma/releases/tag/v1.2.1
[1.2.0]: https://github.com/ro-ag/croma/releases/tag/v1.2.0
[1.1.4]: https://github.com/ro-ag/croma/releases/tag/v1.1.4
[1.1.3]: https://github.com/ro-ag/croma/releases/tag/v1.1.3
[#259]: https://github.com/ro-ag/croma/issues/259
[#260]: https://github.com/ro-ag/croma/pull/260
[#261]: https://github.com/ro-ag/croma/pull/261
[#250]: https://github.com/ro-ag/croma/issues/250
[#251]: https://github.com/ro-ag/croma/pull/251
[#244]: https://github.com/ro-ag/croma/issues/244
[#245]: https://github.com/ro-ag/croma/issues/245
[#246]: https://github.com/ro-ag/croma/issues/246
[#248]: https://github.com/ro-ag/croma/issues/248

## [1.1.2] - 2026-07-04

### Added

- **Croma private carrier warning suppression.** Library callers can now silence
  expected forward-compatibility warnings for unknown `[I:croma-*]`, `I:croma-*`,
  and `%%croma-*` carriers via `ParseOptions::suppress_croma_carrier_warnings()`
  or `ExportOptions::suppress_croma_carrier_warnings()`. The CLI exposes the same
  filter as `--silence-croma-carrier-warnings`; ordinary unsupported directives
  still warn.

[1.1.2]: https://github.com/ro-ag/croma/releases/tag/v1.1.2

## [1.1.1] - 2026-06-30

A MusicXML-reader fidelity patch: multi-part scores with heterogeneous
`<divisions>`, `<movement-title>`-only metadata, named composers, and piano grand
staves now survive the `MusicXML → ABC → MusicXML` round-trip. ([#241])

### Added

- **Multi-staff grand-staff round-trip.** A piano grand staff — one `<part>` with
  `<staves>2` and a `<clef>` per staff — now reconstructs its staves, routes each
  voice to its staff, and projects a `%%score {…}` brace, so the lower staff's
  bass clef survives the round trip instead of reading in treble. A brace over
  distinct part ids (a `<part-group symbol="brace">`) still stays separate parts.
  ([#241])

### Fixed

- **Per-part `<divisions>`** ([#239]). The reader took the first `<divisions>` in
  document order and applied it to every part, so a part declaring a different
  divisions value — e.g. a piano staff at `8` against a vocal staff at `48` — had
  every duration scaled by the ratio, shrinking each bar to a fraction of its
  length. Each part, and each measure, now decodes `<duration>` against its own
  `<divisions>`.
- **`<movement-title>` fallback** ([#240]). A score titled only via top-level
  `<movement-title>` (common in Finale/MuseScore exports) read back with no title
  and lost its `T:` line. The reader now falls back to `<movement-title>` when
  `<work><work-title>` is absent; `<work-title>` still wins when both are present.
- **Composer projection.** `<creator type="composer">` now projects to the ABC
  `C:` field, so a composer survives `MusicXML → ABC → MusicXML` instead of
  surviving only as `<credit>` words. ([#241])

[1.1.1]: https://github.com/ro-ag/croma/releases/tag/v1.1.1
[#239]: https://github.com/ro-ag/croma/issues/239
[#240]: https://github.com/ro-ag/croma/issues/240
[#241]: https://github.com/ro-ag/croma/pull/241

## [1.1.0] - 2026-06-29

This release makes croma's `MusicXML → ABC → MusicXML` round-trip lossless across
the foreign-import surface, via a private **carrier** system, and adds a
`croma agent` help surface so AI agents can author those annotations.

### Added

- **Private carrier system (`[I:croma-*]` / `%%croma-*`).** Namespaced
  annotations that round-trip MusicXML facts ABC 2.1 cannot natively express,
  while staying ignorable by other ABC tools (abc2midi / abcm2ps / abcjs). The
  convention, syntax, the `-hex=` rule, and the full catalogue are documented in
  [`docs/carriers.md`](docs/carriers.md). ([#234])
- **`croma agent` — help topics for AI agents / LLMs**, plus a `croma-core`
  library API (`agent_topics()`, `find_agent_topic()`, `AgentTopic`). Each
  carrier is framed as a task with its syntax, a copy-paste ABC example, and a
  `verify` command, so an agent can author ABC annotations that persist to
  MusicXML. `croma-core` stays zero-dependency. ([#236])
- **Cross-voice slur carrier (`[I:croma-xvoice-slur]`).** A slur whose start and
  stop are in different voices — which ABC `(`/`)` cannot span — now round-trips
  losslessly. ([#234])
- **Lossless MusicXML round-trip across the foreign-import surface**
  ([#193]–[#233]): carry-through for part/voice origin metadata and ids, per-note
  and unpitched MIDI instrument maps, functional `<harmony>` text, printed and
  playback-only tempo text, duplicate and extended lyrics, articulations,
  tremolos, technical notations, spanners, grace decorations, extended dynamics,
  tuplet display and wide tuplets, measure labels, sparse-voice gaps, meter
  restatements, `<backup>`/`<forward>` cursor moves, and asymmetric clef-change
  cursors.

### Fixed

- Chord-closing slur stops attach to the chord head ([#229]); chord-led lyric
  extend/duplicate carriers ride to the chord head ([#230]); control characters
  are normalised in carrier names and section-label projection; a bare root is
  emitted for unmodellable harmony kinds; and the final niche PDMX
  reader-roundtrip residual is cleared ([#233]).

[#193]: https://github.com/ro-ag/croma/issues/193
[#229]: https://github.com/ro-ag/croma/issues/229
[#230]: https://github.com/ro-ag/croma/issues/230
[#233]: https://github.com/ro-ag/croma/issues/233
[#234]: https://github.com/ro-ag/croma/issues/234
[#236]: https://github.com/ro-ag/croma/issues/236

## [1.0.2] - 2026-06-27

### Fixed

- **Score→ABC writer now emits per-voice `%%MIDI` directives.** The writer
  (`croma read` / `croma musicxml2abc`) dropped `Voice::midi_instrument` /
  `Voice::midi_transpose`, so a `MusicXML → ABC → MusicXML` round-trip lost all
  instrument routing and collapsed every part onto the default channel. It now
  re-emits `%%MIDI program`/`channel`/`control 7`/`control 10`/`transpose` after
  each voice's `V:` switch — the inverse of the forward MusicXML projection — so
  program, channel and transpose survive value-for-value. ([#189])

[#189]: https://github.com/ro-ag/croma/issues/189

## [1.0.1] - 2026-06-18

### Changed

- Adopt **lsp-types 0.97** in `croma-lsp` (migrate the removed `Url` to the new
  `Uri` type; key the document store and workspace edits on it).
- Dependency updates: `roxmltree` 0.20→0.21, `anstream` 0.6→1.0, `criterion`
  (dev) 0.5→0.8, plus GitHub Actions bumps (checkout, cache, setup-uv,
  upload/download-artifact).

### CI

- The `gates` workflow now skips on Dependabot PRs (they can't read the
  `CROMA_TEST_TOKEN` secret needed to clone croma-test); `ci` + `audit` still
  gate those PRs.

## [1.0.0] - 2026-06-18

First **public** release. The four crates (`croma-core`, `croma-fmt`,
`croma-cli`, `croma-lsp`) are published to crates.io in lockstep at `1.0.0`, and
prebuilt CLI + `croma-lsp` binaries ship for macOS / Linux / Windows via GitHub
Releases.

### Changed

- **Relicensed to Apache-2.0** (from MIT). Commercial use is allowed but must
  retain the attribution in `NOTICE`; the software is provided as-is, with no
  warranty or liability.
- **Repository split.** The corpus-scale proving suite — the Python provers, the
  10k ABC corpus, the abc2xml comparator + whitelist/dropped baseline, the ABC
  spec knowledge base, the divergence-triage tooling, the progress tracker, and
  the design-decisions trail — moved to the separate companion `croma-test`
  repository. croma is now a lean Rust toolkit that builds and tests standalone;
  corpus-scale proofs run from croma-test. `croma-core` remains zero-dependency
  and crates.io-publishable.

### Added

- A comprehensive README (capabilities, the 10k-corpus proof results, a benchmark
  baseline, and an `abc2xml` comparison) and a `CONTRIBUTING` guide.

## 0.9.0 - 2026-06-17 (internal milestone, never tagged)

First public, crates.io-ready release of the Croma toolkit. All four workspace
crates (`croma-core`, `croma-fmt`, `croma-cli`, `croma-lsp`) ship in lockstep at
`0.9.0`.

### Added

- **ABC -> MusicXML exporter** (`croma-core`): a library-first ABC 2.1 parser and
  MusicXML writer. The exporter is corpus-proven, producing a structural match
  against abc2xml on 9390 of 9390 adjudicated files in the 10k-file ABC corpus.
  The default build is zero-dependency and publishable as a normal crates.io crate.
- **Formatter** (`croma-fmt`, `croma fmt` / `croma fmt --auto-fix`): a canonical
  ABC pretty-printer built on the core surface model. Formatting is idempotent and
  lossless over the full 10k-file corpus; `--auto-fix` additionally sanitizes loose
  source (multi-voice alignment, redundant/malformed barlines, whitespace).
- **MusicXML -> ABC reader** (`croma read` / `croma musicxml2abc`): inverts croma's
  own writer (self-loop 9935/9935) and reads foreign MusicXML dialects (abc2xml,
  MuseScore, Finale, Sibelius) with 98.50% structural parity against music21. The
  reader's only dependency (`roxmltree`) is opt-in via the `croma-core`
  `musicxml-reader` feature and ships with the CLI binary, never the library default.
- **Language server** (`croma-lsp`): a stdio LSP implementation, a thin adapter over
  `croma-core` and `croma-fmt`, providing diagnostics, formatting, semantic tokens,
  document symbols, folding ranges, hover, completion, and code actions.
- **Editor integration**: a reusable `tree-sitter-abc` grammar (Zed, web/WASM,
  Markdown ` ```abc ` injection, Neovim/Helix) and a Zed editor extension wiring the
  grammar to `croma-lsp`.
- **Benchmark suite**: a criterion-based performance baseline covering parser,
  writer, reader, formatter, corpus throughput, and LSP latency, with a committed
  reference report in [`docs/benchmarks.md`](docs/benchmarks.md).

[Unreleased]: https://github.com/ro-ag/croma/compare/v1.9.0...HEAD
[1.9.0]: https://github.com/ro-ag/croma/compare/v1.8.0...v1.9.0
[1.8.0]: https://github.com/ro-ag/croma/compare/v1.7.0...v1.8.0
[1.7.0]: https://github.com/ro-ag/croma/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/ro-ag/croma/compare/v1.5.0...v1.6.0
[1.5.0]: https://github.com/ro-ag/croma/compare/v1.4.0...v1.5.0
[1.4.0]: https://github.com/ro-ag/croma/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/ro-ag/croma/compare/v1.2.1...v1.3.0
[1.1.0]: https://github.com/ro-ag/croma/compare/v1.0.2...v1.1.0
[1.0.2]: https://github.com/ro-ag/croma/compare/v1.0.1...v1.0.2
[1.0.1]: https://github.com/ro-ag/croma/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/ro-ag/croma/releases/tag/v1.0.0
