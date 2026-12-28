use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::model::{
    BarlineKind, Fraction, Measure, MeasureBarline, MeasureId, MidiInstrumentModel, Part,
    RepeatEndingCloseLocation, RepeatEndingCloseType, RepeatEndingPartModel, Score,
    ScoreDirectiveTokenKindModel, TimedEvent, TimedEventKind, TimelineEventKind,
};

use super::{
    BarlineLocation, EndingType, MeasureSequence, MusicXmlWriter, SequenceEvent,
    attributes::{initial_key_for_part, initial_meter_for_part},
    barline::EndingDisplay,
    conflicting_ending_warning,
    direction::part_has_lyrics,
};

impl<'score> MusicXmlWriter<'score> {
    /// `W:` post-tune words are text printed after the tune (ABC 2.1), not music
    /// aligned to notes. MusicXML represents such page-level text with
    /// score-header `<credit>` elements rather than in-measure directions.
    pub(crate) fn write_credits(&mut self) {
        for line in &self.score.metadata.post_tune_lyrics {
            if line.text.trim().is_empty() {
                continue;
            }
            self.xml.start("credit", &[("page", "1")]);
            self.xml.text_element("credit-words", &line.text);
            self.xml.end("credit");
        }
    }

    pub(crate) fn write_metadata(&mut self) {
        if let Some(title) = &self.score.metadata.title {
            self.xml.start("work", &[]);
            self.xml.text_element("work-title", &title.text);
            self.xml.end("work");
        }

        if !self.score.metadata.composers.is_empty() {
            self.xml.start("identification", &[]);
            for composer in &self.score.metadata.composers {
                self.xml
                    .text_element_attrs("creator", &[("type", "composer")], &composer.text);
            }
            self.xml.end("identification");
        }
    }

    pub(crate) fn write_part_list(&mut self) {
        let groups = score_part_groups(self.score);
        self.xml.start("part-list", &[]);
        for (index, part) in self.score.parts.iter().enumerate() {
            // Groups opening here, outermost first.
            let mut opening: Vec<&PartGroupSpan> =
                groups.iter().filter(|group| group.first == index).collect();
            opening.sort_by_key(|group| (std::cmp::Reverse(group.last), group.number));
            for group in opening {
                let number = group.number.to_string();
                self.xml.start(
                    "part-group",
                    &[("number", number.as_str()), ("type", "start")],
                );
                self.xml.text_element("group-symbol", group.symbol);
                self.xml.end("part-group");
            }

            let id = self.ids.part(index).to_owned();
            self.xml.start("score-part", &[("id", id.as_str())]);
            self.xml
                .text_element("part-name", part_name(part, self.score).as_str());
            self.write_part_instruments(part, index);
            self.xml.end("score-part");

            // Groups closing here, innermost first.
            let mut closing: Vec<&PartGroupSpan> =
                groups.iter().filter(|group| group.last == index).collect();
            closing.sort_by_key(|group| {
                (
                    std::cmp::Reverse(group.first),
                    std::cmp::Reverse(group.number),
                )
            });
            for group in closing {
                let number = group.number.to_string();
                self.xml.empty(
                    "part-group",
                    &[("number", number.as_str()), ("type", "stop")],
                );
            }
        }
        self.xml.end("part-list");
    }

    /// Emit `<score-instrument>` / `<midi-instrument>` for each voice in this
    /// part that carries score-translatable `%%MIDI` sound metadata (program,
    /// channel, CC7 volume, CC10 pan, or MusicXML-origin `midi-unpitched`). The
    /// instrument name is the General MIDI name when a program is present,
    /// otherwise the part name (never abc2xml's literal "no name" filler).
    /// abc2midi/GM programs are 0-based; the MusicXML `<midi-program>` is
    /// 1-based (GM+1). `<volume>` is `cc / 1.27` and `<pan>` is
    /// `cc / 127 * 180 - 90`, matching abc2xml.
    fn write_part_instruments(&mut self, part: &Part, part_index: usize) {
        let fallback_name = part_name(part, self.score);
        let instruments: Vec<(String, String, Option<MidiInstrumentModel>)> =
            if part.instruments.is_empty() {
                part.voices
                    .iter()
                    .filter_map(|voice| {
                        let midi = voice.midi_instrument?;
                        midi.has_content().then_some((voice, midi))
                    })
                    .enumerate()
                    .map(|(seq, (voice, midi))| {
                        let name = voice_instrument_name(voice).unwrap_or_else(|| {
                            midi.program.map_or_else(
                                || fallback_name.clone(),
                                |program| gm_program_name(program).to_owned(),
                            )
                        });
                        let id = self.ids.instrument(part_index, seq);
                        (id.to_owned(), name, Some(midi))
                    })
                    .collect()
            } else {
                part.instruments
                    .iter()
                    .enumerate()
                    .filter(|(_, instrument)| !instrument.id.trim().is_empty())
                    .map(|(position, instrument)| {
                        let name = instrument
                            .name
                            .as_ref()
                            .map(|name| name.text.clone())
                            .or_else(|| {
                                instrument
                                    .midi
                                    .and_then(|midi| midi.program)
                                    .map(|program| gm_program_name(program).to_owned())
                            })
                            .unwrap_or_else(|| fallback_name.clone());
                        let id = self.ids.instrument(part_index, position);
                        (id.to_owned(), name, instrument.midi)
                    })
                    .collect()
            };
        if instruments.is_empty() {
            return;
        }
        // MusicXML orders all <score-instrument> before all <midi-instrument>
        // within a <score-part>.
        for (instrument_id, name, _) in &instruments {
            self.xml
                .start("score-instrument", &[("id", instrument_id.as_str())]);
            self.xml.text_element("instrument-name", name);
            self.xml.end("score-instrument");
        }
        for (instrument_id, _, midi) in &instruments {
            let Some(midi) = midi.as_ref().filter(|midi| midi.has_content()) else {
                continue;
            };
            self.xml
                .start("midi-instrument", &[("id", instrument_id.as_str())]);
            if let Some(channel) = midi.channel {
                self.xml.text_element("midi-channel", &channel.to_string());
            }
            if let Some(program) = midi.program {
                self.xml
                    .text_element("midi-program", &(u16::from(program) + 1).to_string());
            }
            if let Some(unpitched) = midi.midi_unpitched {
                self.xml
                    .text_element("midi-unpitched", &unpitched.to_string());
            }
            if let Some(volume) = midi.volume_cc {
                self.xml.text_element(
                    "volume",
                    &format!("{:.2}", f64::from(volume.min(127)) / 1.27),
                );
            }
            if let Some(pan) = midi.pan_cc {
                self.xml.text_element("pan", &musicxml_pan_from_cc(pan));
            }
            self.xml.end("midi-instrument");
        }
    }

    pub(crate) fn write_part(&mut self, part: &'score Part, part_index: usize) {
        let id = self.ids.part(part_index).to_owned();
        self.part_index = part_index;
        self.active_key = initial_key_for_part(part)
            .cloned()
            .or_else(|| self.score.metadata.key.clone());
        self.octave_lines.clear();
        self.active_meter = initial_meter_for_part(part)
            .or(self.score.metadata.meter.as_ref())
            .cloned();
        self.slur_numbers = Default::default();
        self.tie_numbers = Default::default();
        self.lyric_hyphen_open.clear();
        self.open_tuplets.clear();
        self.part_has_lyrics = part_has_lyrics(part);
        let index = MeasureIndex::new(part);
        self.xml.start("part", &[("id", id.as_str())]);
        let mut pending_left_repeat = false;
        let measure_ids = part_measure_ids(part);
        let voice_numbers = part_voice_numbers(part);
        let overlay_voice_numbers = overlay_voice_numbers(part, &voice_numbers);
        let ending_stops = ending_stop_schedule(&index, &measure_ids);
        for (measure_position, measure_id) in measure_ids.iter().enumerate() {
            self.measure_changes.clear();
            let measure_refs = index.measures(*measure_id);
            let number = measure_display_number(&measure_refs, *measure_id);
            self.xml.start("measure", &[("number", number.as_str())]);
            if measure_position == 0 {
                self.write_attributes(part);
                self.write_initial_directions(part_index == 0);
            }

            let left_barlines = unique_barlines(&measure_refs, true);
            // A <barline> holds one <ending>. Voices that share the part mostly
            // agree on it; where they do not, the first one's is written.
            let mut endings = unique_endings(&measure_refs);
            if endings.len() > 1 {
                if let Some(span) = measure_refs
                    .iter()
                    .flat_map(|measure| &measure.repeat_endings)
                    .find(|ending| ending_display(ending) == endings[1])
                    .map(|ending| ending.span)
                {
                    self.diagnostics.push(conflicting_ending_warning(span));
                }
                endings.truncate(1);
            }
            // A left forward-repeat is either deferred from a previous
            // RepeatBoth / trailing `|:` (`pending_left_repeat`) or a leading
            // `|:` in this measure (`unique_barlines(left)` only ever yields
            // RepeatStart).
            let has_left_repeat = pending_left_repeat
                || left_barlines
                    .iter()
                    .any(|barline| barline.kind == BarlineKind::RepeatStart);
            pending_left_repeat = false;

            if has_left_repeat && !endings.is_empty() {
                // `:|:[2` / `|:[2`: the forward repeat and the ending start share
                // one measure edge — emit a SINGLE <barline location="left">
                // carrying bar-style + <ending> + <repeat> so a standard consumer
                // (music21) keeps the forward repeat instead of dropping it (Bug 8).
                self.write_ending_barline(
                    BarlineLocation::Left,
                    &endings,
                    EndingType::Start,
                    Some(BarlineKind::RepeatStart),
                );
            } else {
                if has_left_repeat {
                    self.write_barline(BarlineLocation::Left, BarlineKind::RepeatStart, &[]);
                }
                if !endings.is_empty() {
                    self.write_ending_barline(
                        BarlineLocation::Left,
                        &endings,
                        EndingType::Start,
                        None,
                    );
                }
            }
            let explicit_closes = unique_ending_closes(&measure_refs);
            let explicit_left_closes = explicit_closes
                .iter()
                .filter(|close| close.location == RepeatEndingCloseLocation::Left)
                .cloned()
                .collect::<Vec<_>>();
            if !explicit_left_closes.is_empty() {
                self.write_ending_close_barlines(
                    BarlineLocation::Left,
                    &explicit_left_closes,
                    None,
                );
            }

            if let Some(count) = unique_multiple_rest(&measure_refs) {
                self.write_multiple_rest_measure_style(count);
            }

            let sequences = measure_sequences(
                part,
                &index,
                *measure_id,
                &voice_numbers,
                &overlay_voice_numbers,
            );
            for (sequence_index, sequence) in sequences.iter().enumerate() {
                let cursor = self.write_sequence(sequence, part);
                if let Some(next_sequence) = sequences.get(sequence_index + 1) {
                    let backup = next_sequence.musicxml_sequence_backup.unwrap_or(cursor);
                    if backup != Fraction::zero() {
                        self.write_backup(backup);
                    }
                }
            }

            // An ending bracket may span several measures (ABC 2.1 §4.9); the
            // schedule says which measure's right barline closes the bracket
            // opened at its `[N`.
            let explicit_right_closes = explicit_closes
                .iter()
                .filter(|close| close.location == RepeatEndingCloseLocation::Right)
                .cloned()
                .collect::<Vec<_>>();
            let mut explicit_closes_pending =
                (!explicit_right_closes.is_empty()).then_some(&explicit_right_closes);
            let mut stop_endings = if explicit_closes_pending.is_some() {
                None
            } else {
                ending_stops[measure_position].as_deref()
            };
            let right_barlines = unique_barlines(&measure_refs, false);
            for barline in &right_barlines {
                if let Some(closes) = explicit_closes_pending.take() {
                    self.write_ending_close_barlines(
                        BarlineLocation::Right,
                        closes,
                        Some(barline.kind),
                    );
                } else if let Some(stops) = stop_endings.take() {
                    self.write_ending_barline(
                        BarlineLocation::Right,
                        stops,
                        EndingType::Stop,
                        Some(barline.kind),
                    );
                } else {
                    self.write_barline(BarlineLocation::Right, barline.kind, &[]);
                }
                if barline.kind == BarlineKind::RepeatBoth {
                    pending_left_repeat = true;
                }
            }
            // A bracket forced shut here (next measure opens another ending,
            // or the part ends) with no written right barline still needs its
            // <ending type="stop"> on an implicit regular barline.
            if let Some(closes) = explicit_closes_pending.take() {
                self.write_ending_close_barlines(BarlineLocation::Right, closes, None);
            } else if let Some(stops) = stop_endings.take() {
                self.write_ending_barline(BarlineLocation::Right, stops, EndingType::Stop, None);
            }

            // A trailing `|:` (a forward repeat that follows content rather than
            // opening its measure) is stored in this measure but begins the
            // *next* measure's repeated section. Defer it like a `RepeatBoth`'s
            // left half so it is emitted as the next measure's LEFT barline.
            if trailing_left_repeat_pending(&measure_refs) {
                pending_left_repeat = true;
            }

            self.xml.end("measure");
        }
        self.xml.end("part");
    }

    fn write_ending_close_barlines(
        &mut self,
        location: BarlineLocation,
        closes: &[EndingCloseDisplay],
        repeat_kind: Option<BarlineKind>,
    ) {
        let mut grouped: BTreeMap<EndingType, Vec<EndingDisplay>> = BTreeMap::new();
        for close in closes {
            grouped
                .entry(close.kind)
                .or_default()
                .push(close.ending.clone());
        }
        let mut first = true;
        for (kind, mut endings) in grouped {
            endings.truncate(1);
            self.write_ending_barline(
                location,
                &endings,
                kind,
                first.then_some(repeat_kind).flatten(),
            );
            first = false;
        }
    }
}

/// One `%%score`/`%%staves` bracket or brace as a `<part-group>`: the run of
/// parts `first..=last` it encloses, and its number (unique, in opening order).
struct PartGroupSpan {
    symbol: &'static str,
    first: usize,
    last: usize,
    number: usize,
}

/// The `<part-group>`s for the score's grouping directive (the same one
/// `part_layouts` laid the parts out from: the last with a voice in it). A
/// `[ ]` is a bracket and a `{ }` a brace; parentheses only merge voices onto a
/// staff. A group is emitted when it spans two or more parts that sit next to
/// each other in the part list: a brace over the staves of one part is that
/// part's grand staff, not a group. Bar-line continuation (`|` in the
/// directive) is not mapped to `<group-barline>`.
fn score_part_groups(score: &Score) -> Vec<PartGroupSpan> {
    let Some(directive) = score.metadata.directives.iter().rev().find(|directive| {
        directive
            .tokens
            .iter()
            .any(|token| matches!(token.kind, ScoreDirectiveTokenKindModel::Voice(_)))
    }) else {
        return Vec::new();
    };
    let part_of = |id: &str| {
        score
            .parts
            .iter()
            .position(|part| part.voices.iter().any(|voice| voice.id.value == id))
    };

    // Open groups: (symbol, opening order, parts seen so far).
    let mut open: Vec<(char, usize, BTreeSet<usize>)> = Vec::new();
    let mut opened = 0usize;
    let mut groups = Vec::new();
    for token in &directive.tokens {
        match &token.kind {
            ScoreDirectiveTokenKindModel::GroupStart(symbol @ ('[' | '{')) => {
                opened += 1;
                open.push((*symbol, opened, BTreeSet::new()));
            }
            ScoreDirectiveTokenKindModel::GroupEnd(']' | '}') => {
                let Some((symbol, number, parts)) = open.pop() else {
                    continue;
                };
                let (Some(&first), Some(&last)) = (parts.first(), parts.last()) else {
                    continue;
                };
                if first < last && parts.len() == last - first + 1 {
                    groups.push(PartGroupSpan {
                        symbol: if symbol == '{' { "brace" } else { "bracket" },
                        first,
                        last,
                        number,
                    });
                }
            }
            ScoreDirectiveTokenKindModel::Voice(id) => {
                if let Some(part) = part_of(id) {
                    for (_, _, parts) in &mut open {
                        parts.insert(part);
                    }
                }
            }
            _ => {}
        }
    }
    groups
}

fn part_name(part: &Part, score: &Score) -> String {
    part.name
        .as_ref()
        .or(score.metadata.title.as_ref())
        .map(|line| line.text.clone())
        .or_else(|| {
            part.voices.iter().find_map(|voice| {
                voice
                    .properties
                    .name
                    .as_ref()
                    .or(voice.properties.nm.as_ref())
                    .map(|line| line.text.clone())
            })
        })
        .unwrap_or_else(|| "Music".to_owned())
}

fn musicxml_pan_from_cc(pan: u8) -> String {
    if pan == 64 {
        "0.00".to_owned()
    } else {
        format!("{:.2}", f64::from(pan.min(127)) / 127.0 * 180.0 - 90.0)
    }
}

fn voice_instrument_name(voice: &crate::model::Voice) -> Option<String> {
    voice
        .properties
        .nm
        .as_ref()
        .or(voice.properties.name.as_ref())
        .map(|line| line.text.clone())
}

/// General MIDI program name for a 0-based program number, used for the
/// `<instrument-name>` of a translated `%%MIDI program`. Matches the abc2xml
/// `inst_tb` table (GM Level 1 sound set). `program` is guaranteed `<= 127` by
/// the lowering, but an out-of-range value falls back to the GM default.
fn gm_program_name(program: u8) -> &'static str {
    GM_PROGRAM_NAMES
        .get(program as usize)
        .copied()
        .unwrap_or(GM_PROGRAM_NAMES[0])
}

/// General MIDI Level 1 instrument names, indexed by 0-based program number.
/// Spelling follows abc2xml's `inst_tb` for parity with reference output
/// (abc2xml.py, Willem G. Vree, LGPL; credited in THIRD_PARTY_NOTICES.md).
const GM_PROGRAM_NAMES: [&str; 128] = [
    "acoustic_grand_piano",
    "bright_acoustic_piano",
    "electric_grand_piano",
    "honkytonk_piano",
    "electric_piano_1",
    "electric_piano_2",
    "harpsichord",
    "clavinet",
    "celesta",
    "glockenspiel",
    "music_box",
    "vibraphone",
    "marimba",
    "xylophone",
    "tubular_bells",
    "dulcimer",
    "drawbar_organ",
    "percussive_organ",
    "rock_organ",
    "church_organ",
    "reed_organ",
    "accordion",
    "harmonica",
    "tango_accordion",
    "acoustic_guitar_nylon",
    "acoustic_guitar_steel",
    "electric_guitar_jazz",
    "electric_guitar_clean",
    "electric_guitar_muted",
    "overdriven_guitar",
    "distortion_guitar",
    "guitar_harmonics",
    "acoustic_bass",
    "electric_bass_finger",
    "electric_bass_pick",
    "fretless_bass",
    "slap_bass_1",
    "slap_bass_2",
    "synth_bass_1",
    "synth_bass_2",
    "violin",
    "viola",
    "cello",
    "contrabass",
    "tremolo_strings",
    "pizzicato_strings",
    "orchestral_harp",
    "timpani",
    "string_ensemble_1",
    "string_ensemble_2",
    "synth_strings_1",
    "synth_strings_2",
    "choir_aahs",
    "voice_oohs",
    "synth_choir",
    "orchestra_hit",
    "trumpet",
    "trombone",
    "tuba",
    "muted_trumpet",
    "french_horn",
    "brass_section",
    "synth_brass_1",
    "synth_brass_2",
    "soprano_sax",
    "alto_sax",
    "tenor_sax",
    "baritone_sax",
    "oboe",
    "english_horn",
    "bassoon",
    "clarinet",
    "piccolo",
    "flute",
    "recorder",
    "pan_flute",
    "blown_bottle",
    "shakuhachi",
    "whistle",
    "ocarina",
    "lead_1_square",
    "lead_2_sawtooth",
    "lead_3_calliope",
    "lead_4_chiff",
    "lead_5_charang",
    "lead_6_voice",
    "lead_7_fifths",
    "lead_8_bass__lead",
    "pad_1_new_age",
    "pad_2_warm",
    "pad_3_polysynth",
    "pad_4_choir",
    "pad_5_bowed",
    "pad_6_metallic",
    "pad_7_halo",
    "pad_8_sweep",
    "fx_1_rain",
    "fx_2_soundtrack",
    "fx_3_crystal",
    "fx_4_atmosphere",
    "fx_5_brightness",
    "fx_6_goblins",
    "fx_7_echoes",
    "fx_8_scifi",
    "sitar",
    "banjo",
    "shamisen",
    "koto",
    "kalimba",
    "bagpipe",
    "fiddle",
    "shanai",
    "tinkle_bell",
    "agogo",
    "steel_drums",
    "woodblock",
    "taiko_drum",
    "melodic_tom",
    "synth_drum",
    "reverse_cymbal",
    "guitar_fret_noise",
    "breath_noise",
    "seashore",
    "bird_tweet",
    "telephone_ring",
    "helicopter",
    "applause",
    "gunshot",
];

fn part_measure_ids(part: &Part) -> Vec<MeasureId> {
    let mut ids = part
        .voices
        .iter()
        .flat_map(|voice| voice.measures.iter().map(|measure| measure.id))
        .collect::<Vec<_>>();
    ids.sort_by_key(|id| (id.index, id.number));
    ids.dedup();
    ids
}

/// What each voice of a part has in each measure, so that writing a measure does
/// not have to go through all of them.
struct MeasureIndex<'score> {
    voices: Vec<VoiceIndex<'score>>,
}

struct VoiceIndex<'score> {
    measures: BTreeMap<(u32, u32), Vec<&'score Measure>>,
    events: BTreeMap<(u32, u32), Vec<&'score TimedEvent>>,
    /// The clef changes with their measure's index and their onset, in order.
    clefs: Vec<(u32, Fraction, &'score str)>,
}

impl<'score> MeasureIndex<'score> {
    fn new(part: &'score Part) -> Self {
        let voices = part
            .voices
            .iter()
            .map(|voice| {
                let mut index = VoiceIndex {
                    measures: BTreeMap::new(),
                    events: BTreeMap::new(),
                    clefs: Vec::new(),
                };
                for measure in &voice.measures {
                    index
                        .measures
                        .entry((measure.id.index, measure.id.number))
                        .or_default()
                        .push(measure);
                }
                for event in &voice.events {
                    index
                        .events
                        .entry((event.measure.index, event.measure.number))
                        .or_default()
                        .push(event);
                    if let TimedEventKind::ClefChange(clef) = &event.kind {
                        index
                            .clefs
                            .push((event.measure.index, event.onset, &clef.clef.text));
                    }
                }
                index
            })
            .collect();
        Self { voices }
    }

    fn measures(&self, id: MeasureId) -> Vec<&'score Measure> {
        self.voices
            .iter()
            .filter_map(|voice| voice.measures.get(&(id.index, id.number)))
            .flatten()
            .copied()
            .collect()
    }
}

impl<'score> VoiceIndex<'score> {
    fn measure(&self, id: MeasureId) -> Option<&'score Measure> {
        self.measures
            .get(&(id.index, id.number))
            .and_then(|measures| measures.first())
            .copied()
    }

    fn events(&self, id: MeasureId) -> &[&'score TimedEvent] {
        self.events
            .get(&(id.index, id.number))
            .map_or(&[], Vec::as_slice)
    }

    /// The clef in force where the measure's notes begin, when it was changed.
    fn clef_at(&self, id: MeasureId) -> Option<&'score str> {
        let changed = self
            .clefs
            .partition_point(|(index, onset, _)| (*index, onset.numerator) <= (id.index, 0));
        self.clefs[..changed].last().map(|(_, _, clef)| *clef)
    }
}

fn measure_display_number(measures: &[&Measure], id: MeasureId) -> String {
    measures
        .iter()
        .find_map(|measure| measure.display_number.as_deref())
        .filter(|number| !number.trim().is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| id.number.to_string())
}

fn measure_sequences<'score>(
    part: &'score Part,
    index: &MeasureIndex<'score>,
    id: MeasureId,
    voice_numbers: &[String],
    overlay_voice_numbers: &BTreeMap<(usize, usize), String>,
) -> Vec<MeasureSequence<'score>> {
    let mut sequences = Vec::new();
    for (voice_index, voice) in part.voices.iter().enumerate() {
        let in_voice = &index.voices[voice_index];
        let measure = in_voice.measure(id);
        let voice_number = voice_numbers
            .get(voice_index)
            .cloned()
            .unwrap_or_else(|| (voice_index + 1).to_string());
        let slur_voice_key = voice.id.value.clone();
        // Engraving context (stem/rest/slur voice-parity + clef middle line).
        let staff = part
            .staves
            .iter()
            .find(|staff| staff.id.value == voice.staff.value);
        let staff_voice_count = staff.map_or(1, |staff| staff.voices.len());
        let voice_slot = staff
            .and_then(|staff| {
                staff
                    .voices
                    .iter()
                    .position(|id| id.value == voice.id.value)
            })
            .unwrap_or(0);
        let clef_text = in_voice
            .clef_at(id)
            .or(voice
                .initial_properties
                .clef
                .as_ref()
                .map(|clef| clef.text.as_str()))
            .map(str::to_owned);
        let has_overlays = measure.is_some_and(|measure| !measure.overlays.is_empty());
        let staff_multivoice = staff_voice_count > 1 || has_overlays;
        let events = in_voice
            .events(id)
            .iter()
            .copied()
            .filter(|event| {
                matches!(
                    event.kind,
                    TimedEventKind::Note(_)
                        | TimedEventKind::Chord(_)
                        | TimedEventKind::Rest(_)
                        | TimedEventKind::Spacer
                        | TimedEventKind::KeyChange(_)
                        | TimedEventKind::MeterChange(_)
                        | TimedEventKind::ClefChange(_)
                        | TimedEventKind::TempoChange(_)
                        | TimedEventKind::SectionLabel(_)
                )
            })
            .map(SequenceEvent::Timed)
            .collect::<Vec<_>>();
        if events.iter().any(SequenceEvent::emits_musicxml) {
            sequences.push(MeasureSequence {
                voice_number,
                slur_voice_key: slur_voice_key.clone(),
                staff: voice.staff,
                expected_duration: measure.and_then(|measure| measure.expected_duration),
                actual_duration: measure
                    .map(|measure| measure.actual_duration)
                    .unwrap_or_else(Fraction::zero),
                unpitched: voice
                    .midi_instrument
                    .and_then(|midi| midi.midi_unpitched)
                    .is_some(),
                musicxml_sequence_backup: events
                    .iter()
                    .find_map(|event| event.attachments().musicxml_sequence_backup),
                staff_voice_slot: voice_slot,
                staff_multivoice,
                clef_text: clef_text.clone(),
                events,
            });
        }
        if let Some(measure) = measure {
            for (overlay_index, overlay) in measure.overlays.iter().enumerate() {
                let overlay_events = overlay
                    .events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event.kind,
                            TimelineEventKind::Note { .. }
                                | TimelineEventKind::Rest { .. }
                                | TimelineEventKind::Spacer
                        )
                    })
                    .map(SequenceEvent::Overlay)
                    .collect::<Vec<_>>();
                if !overlay_events.iter().any(SequenceEvent::emits_musicxml) {
                    continue;
                }
                sequences.push(MeasureSequence {
                    voice_number: overlay_voice_numbers
                        .get(&(voice_index, overlay_index))
                        .cloned()
                        .unwrap_or_else(|| (part.voices.len() + overlay_index + 1).to_string()),
                    slur_voice_key: slur_voice_key.clone(),
                    staff: voice.staff,
                    expected_duration: Some(overlay.expected_duration),
                    actual_duration: overlay.actual_duration,
                    unpitched: voice
                        .midi_instrument
                        .and_then(|midi| midi.midi_unpitched)
                        .is_some(),
                    musicxml_sequence_backup: overlay_events
                        .iter()
                        .find_map(|event| event.attachments().musicxml_sequence_backup),
                    // Overlays sit below the staff's main voices → later parity slot.
                    staff_voice_slot: staff_voice_count + overlay_index,
                    staff_multivoice: true,
                    clef_text: clef_text.clone(),
                    events: overlay_events,
                });
            }
        }
    }
    for sequence in &mut sequences {
        // What takes no time comes before the note at its onset, also when it was
        // written later in the source, in an `&` layer.
        sequence.events.sort_by(|left, right| {
            compare_fraction(left.onset(), right.onset())
                .then_with(|| left.advances_time().cmp(&right.advances_time()))
                .then_with(|| left.source_start().cmp(&right.source_start()))
        });
    }
    sequences
}

fn part_voice_numbers(part: &Part) -> Vec<String> {
    let mut used = BTreeSet::new();
    let mut next = 1u32;
    part.voices
        .iter()
        .map(|voice| {
            if let Some(number) = reader_style_voice_number(&part.id.value, &voice.id.value)
                .filter(|number| !used.contains(number))
            {
                used.insert(number.clone());
                return number;
            }
            let number = next_free_voice_number(&used, &mut next);
            used.insert(number.clone());
            number
        })
        .collect()
}

fn reader_style_voice_number(part_id: &str, voice_id: &str) -> Option<String> {
    if voice_id == part_id {
        return Some("1".to_owned());
    }
    let prefix = format!("{part_id}#");
    let suffix = voice_id.strip_prefix(&prefix)?.trim();
    (!suffix.is_empty()).then(|| suffix.to_owned())
}

fn next_free_voice_number(used: &BTreeSet<String>, next: &mut u32) -> String {
    loop {
        let number = next.to_string();
        *next += 1;
        if !used.contains(&number) {
            return number;
        }
    }
}

fn overlay_voice_numbers(
    part: &Part,
    base_voice_numbers: &[String],
) -> BTreeMap<(usize, usize), String> {
    let mut numbers = BTreeMap::new();
    let mut used = base_voice_numbers.iter().cloned().collect::<BTreeSet<_>>();
    let mut next = 1u32;
    for (voice_index, voice) in part.voices.iter().enumerate() {
        for measure in &voice.measures {
            for (overlay_index, overlay) in measure.overlays.iter().enumerate() {
                if overlay.events.is_empty() {
                    continue;
                }
                numbers
                    .entry((voice_index, overlay_index))
                    .or_insert_with(|| {
                        let number = next_free_voice_number(&used, &mut next);
                        used.insert(number.clone());
                        number
                    });
            }
        }
    }
    numbers
}

fn compare_fraction(left: Fraction, right: Fraction) -> Ordering {
    (u64::from(left.numerator) * u64::from(right.denominator))
        .cmp(&(u64::from(right.numerator) * u64::from(left.denominator)))
}

fn unique_barlines(measures: &[&Measure], left: bool) -> Vec<MeasureBarline> {
    let mut barlines = measures
        .iter()
        .flat_map(|measure| measure.barlines.iter().map(|barline| (*measure, barline)))
        .filter(|(measure, barline)| {
            // A `RepeatStart` is a legitimate LEFT barline only when it leads
            // its measure (no note content precedes it). A trailing `|:` that
            // follows content marks the start of the *next* section's body and
            // is deferred (see `trailing_left_repeat_pending`), so it is never
            // emitted as this measure's left barline.
            let leading = is_leading_barline(measure, barline);
            matches!(
                (left, leading, barline.kind),
                (true, true, BarlineKind::RepeatStart)
                    | (
                        false,
                        false,
                        BarlineKind::Double
                            | BarlineKind::Final
                            | BarlineKind::Initial
                            | BarlineKind::RepeatEnd
                            | BarlineKind::RepeatBoth
                            | BarlineKind::Dotted
                            | BarlineKind::Dashed
                            | BarlineKind::Invisible
                    )
            )
        })
        .map(|(_, barline)| *barline)
        .collect::<Vec<_>>();
    barlines.sort_by_key(|barline| (barline.span.start, barline.span.end, barline.kind as u8));
    // Voices that share the part each write their own copy of the bar line.
    let mut seen = Vec::new();
    barlines.retain(|barline| {
        let new = !seen.contains(&barline.kind);
        if new {
            seen.push(barline.kind);
        }
        new
    });
    barlines
}

/// A barline "leads" its measure when nothing in the measure precedes it, i.e.
/// it opens the measure rather than closing it. ABC stores a trailing `|:`
/// (one that follows note content, like a pickup `E|:` or a mid-tune `...c|:`)
/// in the *preceding* measure's barline vector; such a barline is not leading
/// and its forward-repeat belongs to the measure that begins the repeated body.
fn is_leading_barline(measure: &Measure, barline: &MeasureBarline) -> bool {
    measure.source_span.start == barline.span.start
}

/// True when this measure carries a trailing `RepeatStart` (a `|:` that follows
/// content) whose forward repeat must be deferred to the LEFT barline of the
/// next measure — the one that actually begins the repeated section.
fn trailing_left_repeat_pending(measures: &[&Measure]) -> bool {
    measures.iter().any(|measure| {
        measure.barlines.iter().any(|barline| {
            barline.kind == BarlineKind::RepeatStart && !is_leading_barline(measure, barline)
        })
    })
}

/// For each measure position, the ending-number strings whose volta bracket
/// closes at that measure's right barline. A bracket opened by `[N` (ABC 2.1
/// §4.9: "The Nth ending starts with [N and ends with one of ||, :| |] or
/// [|") closes at the first stopping right barline; a new `[M` while one is
/// open force-closes it at the previous measure. A bracket still open at part
/// end stays open so we do not synthesize a closing barline absent from the
/// source.
fn ending_stop_schedule(
    index: &MeasureIndex<'_>,
    measure_ids: &[MeasureId],
) -> Vec<Option<Vec<EndingDisplay>>> {
    let mut stops: Vec<Option<Vec<EndingDisplay>>> = vec![None; measure_ids.len()];
    let mut open: Option<Vec<EndingDisplay>> = None;
    for (position, measure_id) in measure_ids.iter().enumerate() {
        let measure_refs = index.measures(*measure_id);
        if position > 0
            && open.is_some()
            && unique_barlines(&measure_refs, true)
                .iter()
                .any(|barline| barline.kind == BarlineKind::RepeatStart)
        {
            stops[position - 1] = open.take();
        }
        let mut starts = unique_endings(&measure_refs);
        starts.truncate(1);
        if !starts.is_empty() {
            if let Some(open_endings) = open.take()
                && position > 0
            {
                stops[position - 1] = Some(open_endings);
            }
            open = Some(starts);
        }
        if open.is_some() && !unique_ending_closes(&measure_refs).is_empty() {
            open.take();
            continue;
        }
        if open.is_some()
            && (unique_barlines(&measure_refs, false)
                .iter()
                .any(|barline| stops_repeat_ending_barline(barline.kind))
                || trailing_left_repeat_pending(&measure_refs))
        {
            stops[position] = open.take();
        }
    }
    // A bracket still open at the part end stays open: the source never wrote
    // a closing bar (`||`/`:|`/`|]`/`[|`), and synthesizing a stop here would
    // fabricate a barline the source does not have.
    stops
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct EndingCloseDisplay {
    location: RepeatEndingCloseLocation,
    kind: EndingType,
    ending: EndingDisplay,
}

fn unique_ending_closes(measures: &[&Measure]) -> Vec<EndingCloseDisplay> {
    let mut closes = measures
        .iter()
        .flat_map(|measure| &measure.repeat_ending_closes)
        .map(|close| EndingCloseDisplay {
            location: close.location,
            kind: match close.close_type {
                RepeatEndingCloseType::Stop => EndingType::Stop,
                RepeatEndingCloseType::Discontinue => EndingType::Discontinue,
            },
            ending: ending_display_from_parts(&close.endings),
        })
        .collect::<Vec<_>>();
    closes.sort();
    closes.dedup();
    closes
}

fn stops_repeat_ending_barline(kind: BarlineKind) -> bool {
    // ABC 2.1 §4.10: "The Nth ending starts with [N and ends with one of ||,
    // :| |] or [|" — so the thick-thin `[|` (BarlineKind::Initial) closes an
    // open ending bracket, exactly like ||/|]/:|. Only consulted when an ending
    // is already open (see the `open.is_some()` guard), so this never closes a
    // section-opening `[|` that has no ending in flight.
    matches!(
        kind,
        BarlineKind::Double
            | BarlineKind::Final
            | BarlineKind::RepeatEnd
            | BarlineKind::RepeatBoth
            | BarlineKind::Initial
    )
}

/// The most passes a range is written out to; no score repeats this often.
const MAX_ENDING_RANGE: u32 = 99;

/// Render one volta bracket for MusicXML. Numeric ABC endings use their pass
/// list as the required MusicXML `number` attribute. Text labels from the
/// `["label"` extension need a numeric XML number for readers such as music21,
/// with the source label carried as element text.
fn ending_display(ending: &crate::model::RepeatEndingModel) -> EndingDisplay {
    ending_display_from_parts(&ending.endings)
}

fn ending_display_from_parts(parts: &[RepeatEndingPartModel]) -> EndingDisplay {
    let text = parts.iter().find_map(|part| match part {
        crate::model::RepeatEndingPartModel::Text(text) => Some(text.clone()),
        _ => None,
    });
    if let Some(text) = text {
        return EndingDisplay {
            number: "33".to_owned(),
            text: Some(text),
        };
    }

    // The `number` attribute lists every pass; a range as written is its text.
    let has_range = parts
        .iter()
        .any(|part| matches!(part, RepeatEndingPartModel::Range { .. }));
    let written = parts
        .iter()
        .filter_map(|part| match part {
            RepeatEndingPartModel::Single(number) => Some(number.to_string()),
            RepeatEndingPartModel::Range { start, end } => Some(format!("{start}-{end}")),
            RepeatEndingPartModel::Text(_) => None,
        })
        .collect::<Vec<_>>()
        .join(",");
    if !has_range {
        return EndingDisplay {
            number: written,
            text: None,
        };
    }
    let number = parts
        .iter()
        .filter_map(|part| match part {
            RepeatEndingPartModel::Single(number) => Some(*number..=*number),
            RepeatEndingPartModel::Range { start, end } => {
                Some(*start..=(*end).min(start.saturating_add(MAX_ENDING_RANGE)))
            }
            RepeatEndingPartModel::Text(_) => None,
        })
        .flatten()
        .map(|number| number.to_string())
        .collect::<Vec<_>>()
        .join(",");
    EndingDisplay {
        number,
        text: Some(written),
    }
}

fn unique_endings(measures: &[&Measure]) -> Vec<EndingDisplay> {
    let mut endings = Vec::new();
    for ending in measures
        .iter()
        .flat_map(|measure| &measure.repeat_endings)
        .map(ending_display)
    {
        if !endings.contains(&ending) {
            endings.push(ending);
        }
    }
    endings
}

fn unique_multiple_rest(measures: &[&Measure]) -> Option<u32> {
    measures
        .iter()
        .filter_map(|measure| measure.multiple_rest)
        .find(|count| *count > 1)
}
