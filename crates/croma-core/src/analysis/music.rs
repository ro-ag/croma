//! The score as sounding notes on one clock, with the bars and beats they
//! fall in.

use crate::analysis::chord::{Chord, Tone};
use crate::analysis::key::{Key, Mode};
use crate::model::{
    AlignedSymbolKind, BarlineKind, EventAttachments, Fraction, KeySignatureModel,
    MusicXmlPartInstrumentModel, Part, Pitch, Score, TimedEventKind, TimelineEventKind, Voice,
};

/// Clock ticks in a whole note: divisible by every binary length down to a
/// 256th and by triplets, quintuplets and septuplets of the usual ones.
pub(crate) const WHOLE: i64 = 80_640;
/// No bar is longer on this clock; a longer one is cut (an unmetred tune is
/// one bar).
const MAX_BAR: i64 = WHOLE * 2048;

pub(crate) fn ticks(value: Fraction) -> i64 {
    let ticks =
        i128::from(value.numerator) * i128::from(WHOLE) / i128::from(value.denominator.max(1));
    i64::try_from(ticks).unwrap_or(MAX_BAR).min(MAX_BAR)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Sound {
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) tone: Tone,
    /// Semitones, middle C at 60.
    pub(crate) height: i32,
    /// How much the note counts for the chord: less for passing notes.
    pub(crate) weight: f64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Bar {
    pub(crate) start: i64,
    pub(crate) len: i64,
    /// Length of one beat.
    pub(crate) beat: i64,
    /// Beats that divide in three.
    pub(crate) compound: bool,
    /// How far into its meter the bar starts: a pickup starts late.
    pub(crate) offset: i64,
    /// Beats in the meter, 0 when it has none.
    pub(crate) beats: i64,
    /// The key the signature stands for.
    pub(crate) signature: Key,
    /// Whether the signature named that key (`K:Am`), or only its flats or
    /// sharps are known.
    pub(crate) named: bool,
}

impl Bar {
    /// 0 on the downbeat, 1 in the middle of the bar, 2 on another beat, 3
    /// between beats.
    pub(crate) fn strength(&self, at: i64) -> usize {
        let at = at - self.start + self.offset;
        if at == 0 {
            0
        } else if at % self.beat != 0 {
            3
        } else if self.beats % 2 == 0 && self.beats > 2 && at / self.beat == self.beats / 2 {
            1
        } else {
            2
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Music {
    pub(crate) bars: Vec<Bar>,
    /// By start, then height.
    pub(crate) sounds: Vec<Sound>,
    /// Chord symbols written over the music.
    pub(crate) symbols: Vec<(i64, String)>,
    /// Where a phrase may end, with how strongly the notation says so.
    pub(crate) breaks: Vec<(i64, u32)>,
    /// One tune, with nothing sounding against it: see [`is_tune`].
    pub(crate) alone: bool,
}

impl Music {
    pub(crate) fn bar_at(&self, at: i64) -> usize {
        self.bars
            .partition_point(|bar| bar.start <= at)
            .saturating_sub(1)
    }

    pub(crate) fn end(&self) -> i64 {
        self.bars.last().map_or(0, |bar| bar.start + bar.len)
    }
}

fn is_percussion(part: &Part, voice: &Voice) -> bool {
    let drums = |instrument: &MusicXmlPartInstrumentModel| {
        (instrument.midi)
            .is_some_and(|midi| midi.channel == Some(10) || midi.midi_unpitched.is_some())
    };
    let clef = voice
        .properties
        .clef
        .as_ref()
        .or(voice.initial_properties.clef.as_ref());
    clef.is_some_and(|clef| clef.text.trim().to_ascii_lowercase().starts_with("perc"))
        || voice
            .midi_instrument
            .is_some_and(|midi| midi.channel == Some(10) || midi.midi_unpitched.is_some())
        || (!part.instruments.is_empty() && part.instruments.iter().all(drums))
}

/// Semitones from the written to the sounding pitch.
pub(crate) fn transposition(voice: &Voice) -> i32 {
    let property = voice
        .properties
        .transpose
        .as_ref()
        .and_then(|text| text.text.trim().parse::<i32>().ok());
    property
        .or(voice.midi_transpose.map(i32::from))
        .unwrap_or(0)
        .clamp(-60, 60)
}

/// `semitones` on the line of fifths, by the common interval (a tone down is
/// two flats more, a semitone up five).
fn transposed_fifths(semitones: i32) -> i32 {
    (semitones * 7 + 5).rem_euclid(12) - 5
}

pub(crate) fn sounding(pitch: &Pitch, transpose: i32) -> Option<(Tone, i32)> {
    let written = Tone::from_step(pitch.step, i32::from(pitch.alter))?;
    let tone = Tone(written.0 + transposed_fifths(transpose));
    let natural = Tone::from_step(pitch.step, 0)?.pitch_class() as i32;
    let height = (i32::from(pitch.octave) + 1) * 12 + natural + i32::from(pitch.alter) + transpose;
    Some((tone, height))
}

/// The key a signature stands for, and whether it said so by name.
pub(crate) fn signature_key(model: &KeySignatureModel) -> (Key, bool) {
    let fifths = i32::from(model.fifths);
    // ABC also reads `K:am`.
    let mut display = model.display.trim().to_owned();
    if let Some(step) = display.get_mut(..1) {
        step.make_ascii_uppercase();
    }
    let named = Tone::parse(&display).and_then(|(tonic, rest)| {
        let starts = |word: &str, names: &[&str]| names.iter().any(|name| word.starts_with(name));
        let word = (rest.split_whitespace().next())
            .map(str::to_ascii_lowercase)
            .filter(|word| !word.contains(['=', '^', '_']))
            .unwrap_or_default();
        let minor = word == "m" || starts(&word, &["min", "dor", "phr", "aeo", "loc"]);
        let major = starts(&word, &["maj", "ion", "lyd", "mix"]);
        // A word that goes on from the tonic without a mode is another word.
        if !(minor || major || word.is_empty() || rest.starts_with(char::is_whitespace)) {
            return None;
        }
        let mode = if minor { Mode::Minor } else { Mode::Major };
        // A bare `K:Eb` is also what a converter writes for C minor.
        Some((Key { tonic, mode }, minor || major))
    });
    named.unwrap_or((
        Key {
            tonic: Tone(fifths),
            mode: Mode::Major,
        },
        false,
    ))
}

/// `(beats, ticks a beat, beats in three)` of a meter as written.
fn beats_of(display: &str) -> (i64, i64, bool) {
    let text = display.trim();
    let (count, unit) = match text {
        "C" => (4, 4),
        "C|" => (2, 2),
        _ => text
            .split_once('/')
            .and_then(|(count, unit)| {
                let count = count
                    .trim_matches(['(', ')', ' '])
                    .split('+')
                    .try_fold(0_i64, |sum, part| {
                        sum.checked_add(part.trim().parse::<i64>().ok()?)
                    })?;
                let unit = unit.trim().parse::<i64>().ok()?;
                ((1..=256).contains(&count) && (1..=64).contains(&unit)).then_some((count, unit))
            })
            .unwrap_or((0, 4)),
    };
    if count > 3 && count % 3 == 0 && unit >= 8 {
        (count / 3, WHOLE * 3 / unit, true)
    } else {
        (count, WHOLE / unit, false)
    }
}

fn voices(score: &Score) -> impl Iterator<Item = &Voice> {
    voices_of_parts(score).map(|(_, voice)| voice)
}

fn voices_of_parts(score: &Score) -> impl Iterator<Item = (&Part, &Voice)> {
    (score.parts.iter()).flat_map(|part| part.voices.iter().map(move |voice| (part, voice)))
}

/// The bars of the score, from its longest voice.
pub(crate) fn bars(score: &Score) -> Vec<Bar> {
    let count = voices(score)
        .flat_map(|voice| &voice.measures)
        .map(|measure| measure.id.index as usize + 1)
        .max()
        .unwrap_or(0);
    let mut lengths = vec![0_i64; count];
    for measure in voices(score).flat_map(|voice| &voice.measures) {
        let overlays = measure
            .overlays
            .iter()
            .map(|overlay| overlay.actual_duration);
        for length in overlays.chain([measure.actual_duration]) {
            let slot = &mut lengths[measure.id.index as usize];
            *slot = (*slot).max(ticks(length));
        }
    }
    let concert = |voice: &&Voice| transposed_fifths(transposition(voice)) == 0;
    let pitched = || {
        voices_of_parts(score)
            .filter(|(part, voice)| !is_percussion(part, voice))
            .map(|(_, voice)| voice)
    };
    let reference = (pitched().find(concert))
        .or_else(|| pitched().next())
        .or_else(|| voices(score).next());
    let shift = reference.map_or(0, |voice| transposed_fifths(transposition(voice)));
    let key_of = |model: &KeySignatureModel| {
        let (key, named) = signature_key(model);
        let tonic = Tone(key.tonic.0 + shift);
        (Key { tonic, ..key }, named)
    };
    let mut meter = reference
        .and_then(|voice| voice.initial_meter.as_ref())
        .or(score.metadata.meter.as_ref())
        .map_or((0, WHOLE / 4, false), |meter| beats_of(&meter.display));
    let mut key = reference
        .and_then(|voice| voice.initial_key.as_ref())
        .or(score.metadata.key.as_ref())
        .map_or((Key::C_MAJOR, false), key_of);
    let mut changes = reference
        .into_iter()
        .flat_map(|voice| &voice.events)
        .peekable();
    let mut start = 0;
    let mut out = Vec::with_capacity(count);
    for (index, length) in lengths.into_iter().enumerate() {
        // A change written after the bar's first note counts from the next.
        while let Some(event) = changes.next_if(|event| {
            let bar = event.measure.index as usize;
            bar < index || (bar == index && event.onset.numerator == 0)
        }) {
            match &event.kind {
                TimedEventKind::MeterChange(change) => meter = beats_of(&change.display),
                TimedEventKind::KeyChange(change) => key = key_of(change),
                _ => {}
            }
        }
        let (beats, beat, compound) = meter;
        let full = beats * beat;
        let len = if length > 0 { length } else { full.max(beat) };
        // A tune of one bar is one being written, not a pickup to nothing.
        let pickup = index == 0 && count > 1 && len < full;
        out.push(Bar {
            start,
            len,
            beat,
            compound,
            offset: if pickup { full - len } else { 0 },
            beats,
            signature: key.0,
            named: key.1,
        });
        start += len;
    }
    out
}

/// Whether the first bar of `score` is a pickup, which has the number 0.
pub fn has_pickup(score: &Score) -> bool {
    bars(score).first().is_some_and(|bar| bar.offset > 0)
}

/// Whether the sounds are one tune with nothing against it. A line that
/// mostly leaps is not: it breaks chords.
fn is_tune(sounds: &[Sound]) -> bool {
    let mut moves = 0_usize;
    let mut leaps = 0_usize;
    for pair in sounds.windows(2) {
        if pair[1].start < pair[0].end {
            return false;
        }
        let distance = (pair[1].height - pair[0].height).abs();
        moves += usize::from(distance > 0);
        leaps += usize::from(distance > 2);
    }
    leaps * 3 < moves * 2 || moves < 8
}

pub(crate) fn music(score: &Score, only: &[String]) -> Music {
    let bars = bars(score);
    let mut music = Music::default();
    for (part, voice) in voices_of_parts(score) {
        // A voice belongs to the analysis when it is one of `only`, if that says
        // which, and its notes do when they have a pitch.
        let asked = only.is_empty() || only.contains(&voice.id.value);
        let symbols = music.symbols.len();
        let heard = asked && !is_percussion(part, voice);
        notes_of(voice, &bars, heard, &mut music);
        if !asked {
            music.symbols.truncate(symbols);
        }
    }
    music.bars = bars;
    music
        .sounds
        .sort_by_key(|sound| (sound.start, sound.height));
    music.alone = is_tune(&music.sounds);
    // Of the texts at one place, a chord symbol counts before "rit.".
    (music.symbols).sort_by_key(|(at, text)| (*at, Chord::parse(text).is_none()));
    music.symbols.dedup_by_key(|(at, _)| *at);
    let mut breaks = std::collections::BTreeMap::<i64, u32>::new();
    for (at, strength) in std::mem::take(&mut music.breaks) {
        let slot = breaks.entry(at).or_default();
        *slot = (*slot).max(strength);
    }
    music.breaks = breaks.into_iter().collect();
    music
}

fn notes_of(voice: &Voice, bars: &[Bar], heard: bool, music: &mut Music) {
    let transpose = transposition(voice);
    let mut line: Vec<Sound> = Vec::new();
    for event in &voice.events {
        let Some(bar) = bars.get(event.measure.index as usize) else {
            continue;
        };
        let start = bar.start + ticks(event.onset).min(bar.len);
        let end_of = |duration| (start + ticks(duration)).min(bar.start + bar.len);
        marks_of(
            &event.attachments,
            start,
            end_of(event.duration),
            transpose,
            music,
        );
        let mut add = |pitch: &Pitch, duration| {
            let end = end_of(duration);
            if let Some((tone, height)) = sounding(pitch, transpose).filter(|_| heard)
                && end > start
            {
                line.push(Sound {
                    start,
                    end,
                    tone,
                    height,
                    weight: 1.0,
                });
            }
        };
        match &event.kind {
            TimedEventKind::Note(note) => add(&note.pitch, event.duration),
            TimedEventKind::Chord(chord) => {
                for member in &chord.members {
                    add(&member.pitch, member.duration);
                }
            }
            TimedEventKind::Barline(barline) => match barline.kind {
                BarlineKind::Double | BarlineKind::RepeatEnd | BarlineKind::RepeatBoth => {
                    music.breaks.push((start, 2));
                }
                BarlineKind::Final => music.breaks.push((start, 3)),
                BarlineKind::RepeatStart if start > 0 => music.breaks.push((start, 2)),
                _ => {}
            },
            TimedEventKind::SectionLabel(_) if start > 0 => music.breaks.push((start, 2)),
            _ => {}
        }
    }
    settle_line(line, bars, music);
    if !heard {
        return;
    }
    let mut overlays: Vec<Sound> = Vec::new();
    for measure in &voice.measures {
        let Some(bar) = bars.get(measure.id.index as usize) else {
            continue;
        };
        for event in measure.overlays.iter().flat_map(|overlay| &overlay.events) {
            let TimelineEventKind::Note {
                step,
                octave,
                effective_accidental,
                ..
            } = event.kind
            else {
                continue;
            };
            let pitch = Pitch {
                step,
                alter: effective_accidental.map_or(0, |accidental| accidental.alter()),
                octave,
                spelling_source: event.span,
            };
            let start = bar.start + ticks(event.onset).min(bar.len);
            let end = (start + ticks(event.duration)).min(bar.start + bar.len);
            if let Some((tone, height)) = sounding(&pitch, transpose)
                && end > start
            {
                overlays.push(Sound {
                    start,
                    end,
                    tone,
                    height,
                    weight: 1.0,
                });
            }
        }
    }
    if !overlays.is_empty() {
        settle_line(overlays, bars, music);
    }
}

/// Chord symbols and fermatas on an event.
fn marks_of(marks: &EventAttachments, start: i64, end: i64, transpose: i32, music: &mut Music) {
    // A transposing part's symbols are in its own key.
    if transposed_fifths(transpose) == 0 {
        let aligned = marks
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == AlignedSymbolKind::ChordSymbol)
            .map(|symbol| symbol.text.trim_matches('"'));
        let written = marks
            .chord_symbols
            .iter()
            .map(|symbol| symbol.text.as_str());
        for text in written.chain(aligned) {
            music.symbols.push((start, text.to_owned()));
        }
    }
    let held = |name: &str| matches!(name, "fermata" | "invertedfermata" | "breath" | "caesura");
    if marks.decorations.iter().any(|mark| held(&mark.name)) {
        music.breaks.push((end, 2));
    }
}

/// Weighs one voice's notes by what they do in its line, finds where it
/// breathes, and adds them to the music.
fn settle_line(mut line: Vec<Sound>, bars: &[Bar], music: &mut Music) {
    line.sort_by_key(|sound| (sound.start, -sound.height));
    // The top note of every chord: a chord's inner notes are no melody.
    let tops: Vec<usize> = (0..line.len())
        .filter(|index| *index == 0 || line[index - 1].start != line[*index].start)
        .collect();
    let alone = |place: usize| {
        let next = tops.get(place + 1).copied().unwrap_or(line.len());
        next - tops[place] == 1
    };
    let mut weights: Vec<(usize, f64)> = Vec::new();
    for (place, &index) in tops.iter().enumerate() {
        let sound = line[index];
        let next = tops.get(place + 1).map(|next| line[*next]);
        let bar = bars[bars
            .partition_point(|bar| bar.start <= sound.start)
            .saturating_sub(1)];
        let length = sound.end - sound.start;
        // A rest, or a note held far longer than the beat, lets the line
        // breathe.
        match next {
            Some(next) if next.start - sound.end >= bar.beat => music.breaks.push((sound.end, 1)),
            Some(_) if length >= 2 * bar.beat && length * 2 >= bar.len => {
                music.breaks.push((sound.end, 1));
            }
            None => music.breaks.push((sound.end, 2)),
            _ => {}
        }
        if !alone(place) || length > bar.beat {
            continue;
        }
        let step = |other: Sound| matches!((other.height - sound.height).abs(), 1 | 2);
        let from = place
            .checked_sub(1)
            .map(|previous| line[tops[previous]])
            .filter(|previous| previous.end == sound.start);
        let to = next.filter(|next| next.start == sound.end);
        let between = bar.strength(sound.start) == 3;
        let weight = match (from.map(step), to.map(step)) {
            (Some(true), Some(true)) if between => 0.35,
            (Some(true), Some(true)) => 0.7,
            // An appoggiatura: leapt to, or tied over, and resolved by step.
            (_, Some(true)) if !between && to.is_some_and(|to| to.height < sound.height) => 0.8,
            _ => 1.0,
        };
        weights.push((index, weight));
    }
    for (index, weight) in weights {
        line[index].weight = weight;
    }
    music.sounds.extend(line);
}
