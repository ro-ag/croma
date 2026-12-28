//! What a score is made of, without its notes.

use std::collections::HashMap;
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::Score;
use crate::analysis::bar_ranges;
use crate::analysis::music::{bars, sounding, ticks, transposition};
use crate::model::{
    AlignedSymbol, AlignedSymbolKind, BarlineKind, EventAttachments, Fraction, Pitch,
    RepeatEndingPartModel, TimedEventKind, TimelineEventKind, Voice,
};

/// Something that changes or stands at a bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarChange {
    /// From 1; a pickup is bar 0.
    pub bar: u32,
    /// As ABC writes it: `M:3/4`, `K:Eb`, `Q:1/4=90`, `P:A`, `|:`, `:|`, `[1`.
    pub text: String,
}

/// Bars that are the same, in every voice, as earlier ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passage {
    /// From 1; a pickup is bar 0.
    pub first_bar: u32,
    pub last_bar: u32,
    /// The first of the earlier bars.
    pub same_as: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceOutline {
    pub id: String,
    /// The part it belongs to, from 0.
    pub part: usize,
    pub staff: u32,
    /// Lowest and highest sounding notes, as `C4`; `None` without any.
    pub range: Option<(String, String)>,
    pub notes: u32,
    /// The bars it has no note in, from 1; a pickup is bar 0.
    pub silent_bars: Vec<u32>,
    pub has_lyrics: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoreOutline {
    /// How many there are, a pickup included.
    pub bars: u32,
    /// The first bar is a pickup, and has the number 0.
    pub pickup: bool,
    /// Opening meter, key and tempo, as written.
    pub meter: Option<String>,
    pub key: Option<String>,
    pub tempo: Option<String>,
    pub voices: Vec<VoiceOutline>,
    /// Changes of meter, key and tempo, section labels, repeats and endings,
    /// by bar.
    pub changes: Vec<BarChange>,
    /// Two bars or more that come back unchanged.
    pub passages: Vec<Passage>,
    /// Chord symbols are written over the music.
    pub has_chord_symbols: bool,
}

impl fmt::Display for ScoreOutline {
    /// A line for the score, one for each voice, and one each for what
    /// changes and what comes back.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.head_text())?;
        for voice in &self.voices {
            writeln!(f, "voice {voice}")?;
        }
        write!(f, "{}", self.form_text())
    }
}

impl ScoreOutline {
    /// The number of bars, and the opening meter, key and tempo.
    pub fn head_text(&self) -> String {
        let mut out = format!("bars: {}", self.bars);
        if self.pickup {
            let last = self.bars.saturating_sub(1);
            out.push_str(&format!(", 0 to {last} (bar 0 is a pickup)"));
        }
        for (name, value) in [("M", &self.meter), ("K", &self.key), ("Q", &self.tempo)] {
            if let Some(value) = value {
                out.push_str(&format!(" | {name}:{value}"));
            }
        }
        out
    }

    /// What changes and what comes back, a line each; empty for neither.
    pub fn form_text(&self) -> String {
        let mut out = String::new();
        if !self.changes.is_empty() {
            let changes: Vec<String> = self
                .changes
                .iter()
                .map(|change| format!("{} {}", change.bar, change.text))
                .collect();
            out.push_str(&format!("at bar: {}\n", changes.join("; ")));
        }
        if !self.passages.is_empty() {
            let passages: Vec<String> = self
                .passages
                .iter()
                .map(|passage| {
                    let length = passage.last_bar - passage.first_bar;
                    format!(
                        "{} = {}",
                        bar_ranges(passage.first_bar..=passage.last_bar),
                        bar_ranges(passage.same_as..=passage.same_as + length)
                    )
                })
                .collect();
            out.push_str(&format!("same bars: {}\n", passages.join("; ")));
        }
        out
    }
}

impl fmt::Display for VoiceOutline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.id)?;
        match &self.range {
            Some((low, high)) => write!(f, ": {low} to {high}, {} notes", self.notes)?,
            None => return write!(f, ": no notes"),
        }
        if self.has_lyrics {
            write!(f, ", lyrics")?;
        }
        if !self.silent_bars.is_empty() {
            let bars = bar_ranges(self.silent_bars.iter().copied());
            write!(f, ", silent in {bars}")?;
        }
        Ok(())
    }
}

/// Counts and lists what `score` holds.
pub fn outline(score: &Score) -> ScoreOutline {
    let bars = bars(score);
    let count = bars.len();
    let mut found = ScoreOutline {
        bars: number(count),
        pickup: bars.first().is_some_and(|bar| bar.offset > 0),
        meter: score
            .metadata
            .meter
            .as_ref()
            .map(|meter| meter.display.clone()),
        key: score.metadata.key.as_ref().map(|key| key.display.clone()),
        tempo: score
            .metadata
            .tempo
            .as_ref()
            .map(|tempo| tempo.text.clone()),
        ..ScoreOutline::default()
    };
    let mut contents = vec![DefaultHasher::new(); count];
    for (index, part) in score.parts.iter().enumerate() {
        for voice in &part.voices {
            for hasher in &mut contents {
                voice.id.value.hash(hasher);
            }
            let outline = voice_outline(voice, index, count, &mut contents);
            found.voices.push(outline);
            changes_of(voice, &mut found);
        }
    }
    found.changes.sort_by_key(|change| change.bar);
    let contents: Vec<u64> = contents.iter().map(Hasher::finish).collect();
    let empty: Vec<bool> = (1..=number(count))
        .map(|bar| {
            let silent = |voice: &VoiceOutline| voice.silent_bars.binary_search(&bar).is_ok();
            found.voices.iter().all(silent)
        })
        .collect();
    found.passages = passages(&contents, &empty);
    if found.pickup {
        let silent = found
            .voices
            .iter_mut()
            .flat_map(|voice| &mut voice.silent_bars);
        let changes = found.changes.iter_mut().map(|change| &mut change.bar);
        let passages = found.passages.iter_mut().flat_map(|passage| {
            [
                &mut passage.first_bar,
                &mut passage.last_bar,
                &mut passage.same_as,
            ]
        });
        for bar in silent.chain(changes).chain(passages) {
            *bar = bar.saturating_sub(1);
        }
    }
    found
}

fn number(bar: usize) -> u32 {
    u32::try_from(bar).unwrap_or(u32::MAX)
}

/// `Bb3`, for a sounding pitch.
fn note_name(pitch: &Pitch, transpose: i32) -> Option<(i32, String)> {
    let (tone, height) = sounding(pitch, transpose)?;
    // The octave belongs to the letter: Cb4 is a B key.
    let alter = (tone.0 + 1).div_euclid(7);
    let octave = (height - alter).div_euclid(12) - 1;
    Some((height, format!("{tone}{octave}")))
}

fn voice_outline(
    voice: &Voice,
    part: usize,
    count: usize,
    contents: &mut [DefaultHasher],
) -> VoiceOutline {
    let transpose = transposition(voice);
    let mut low: Option<(i32, String)> = None;
    let mut high: Option<(i32, String)> = None;
    let mut notes = 0_u32;
    let mut sounds = vec![false; count];
    let mut has_lyrics = false;
    let mut add = |bar: usize, onset: Fraction, duration: Fraction, pitch: &Pitch| {
        let (Some(hasher), Some(named)) = (contents.get_mut(bar), note_name(pitch, transpose))
        else {
            return;
        };
        (ticks(onset), ticks(duration), named.0).hash(hasher);
        sounds[bar] = true;
        notes = notes.saturating_add(1);
        if low.as_ref().is_none_or(|low| named.0 < low.0) {
            low = Some(named.clone());
        }
        if high.as_ref().is_none_or(|high| named.0 > high.0) {
            high = Some(named);
        }
    };
    for event in &voice.events {
        let bar = event.measure.index as usize;
        has_lyrics |= !event.attachments.lyrics.is_empty();
        match &event.kind {
            TimedEventKind::Note(note) => add(bar, event.onset, event.duration, &note.pitch),
            TimedEventKind::Chord(chord) => {
                for member in &chord.members {
                    add(bar, event.onset, member.duration, &member.pitch);
                }
            }
            _ => {}
        }
    }
    for measure in &voice.measures {
        for event in measure.overlays.iter().flat_map(|overlay| &overlay.events) {
            has_lyrics |= !event.attachments.lyrics.is_empty() || !event.lyrics.is_empty();
            if let TimelineEventKind::Note {
                step,
                octave,
                effective_accidental,
                ..
            } = event.kind
            {
                let pitch = Pitch {
                    step,
                    alter: effective_accidental.map_or(0, |accidental| accidental.alter()),
                    octave,
                    spelling_source: event.span,
                };
                add(
                    measure.id.index as usize,
                    event.onset,
                    event.duration,
                    &pitch,
                );
            }
        }
    }
    VoiceOutline {
        id: voice.id.value.clone(),
        part,
        staff: voice.staff.value,
        range: low.zip(high).map(|(low, high)| (low.1, high.1)),
        notes,
        silent_bars: (0..count)
            .filter(|bar| !sounds[*bar])
            .map(|bar| number(bar + 1))
            .collect(),
        has_lyrics,
    }
}

fn has_chord_symbol(marks: &EventAttachments) -> bool {
    let aligned = |symbol: &AlignedSymbol| symbol.kind == AlignedSymbolKind::ChordSymbol;
    !marks.chord_symbols.is_empty() || marks.symbols.iter().any(aligned)
}

/// Adds the changes a voice writes; other voices repeat them.
fn changes_of(voice: &Voice, found: &mut ScoreOutline) {
    let mut note = |bar: u32, text: String| {
        let change = BarChange { bar, text };
        if !found.changes.contains(&change) {
            found.changes.push(change);
        }
    };
    let mut has_symbols = (voice.measures.iter())
        .flat_map(|measure| &measure.overlays)
        .flat_map(|overlay| &overlay.events)
        .any(|event| has_chord_symbol(&event.attachments));
    for event in &voice.events {
        let bar = event.measure.index.saturating_add(1);
        has_symbols |= has_chord_symbol(&event.attachments);
        match &event.kind {
            TimedEventKind::MeterChange(meter) => note(bar, format!("M:{}", meter.display)),
            TimedEventKind::KeyChange(key) => note(bar, format!("K:{}", key.display)),
            TimedEventKind::TempoChange(tempo) => {
                let mut text = String::from("Q:");
                if let Some(words) = &tempo.text {
                    text.push_str(&format!("\"{words}\""));
                }
                if let Some(beat) = tempo.beat {
                    text.push_str(&format!(
                        "{}/{}={}",
                        beat.beat_numerator, beat.beat_denominator, beat.bpm
                    ));
                }
                note(bar, text);
            }
            TimedEventKind::SectionLabel(label) => note(bar, format!("P:{label}")),
            TimedEventKind::Barline(barline) => match barline.kind {
                BarlineKind::RepeatStart => {
                    // Written at the end of one bar or the start of the next.
                    let opens_next = event.onset.numerator > 0;
                    note(bar.saturating_add(u32::from(opens_next)), "|:".to_owned());
                }
                BarlineKind::RepeatEnd => note(bar, ":|".to_owned()),
                BarlineKind::RepeatBoth => note(bar, "::".to_owned()),
                _ => {}
            },
            TimedEventKind::RepeatEnding(ending) => {
                let names: Vec<String> = ending
                    .endings
                    .iter()
                    .map(|part| match part {
                        RepeatEndingPartModel::Single(number) => number.to_string(),
                        RepeatEndingPartModel::Range { start, end } => format!("{start}-{end}"),
                        RepeatEndingPartModel::Text(text) => format!("\"{text}\""),
                    })
                    .collect();
                note(bar, format!("[{}", names.join(",")));
            }
            _ => {}
        }
    }
    found.has_chord_symbols |= has_symbols;
}

/// The runs of two bars or more that equal earlier ones, the longest first
/// where they overlap.
fn passages(contents: &[u64], empty: &[bool]) -> Vec<Passage> {
    let mut places: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut out: Vec<Passage> = Vec::new();
    let mut bar = 0;
    while bar < contents.len() {
        let mut best = (0, 0);
        // The first few places are enough: a vamp comes back hundreds of
        // times.
        for &earlier in places.get(&contents[bar]).into_iter().flatten().take(32) {
            // A passage equals bars that come before all of it.
            let length = (0..bar - earlier)
                .take_while(|step| {
                    contents
                        .get(bar + step)
                        .is_some_and(|content| *content == contents[earlier + step])
                })
                .count();
            if length > best.0 {
                best = (length, earlier);
            }
        }
        let (length, earlier) = best;
        let music = |bars: std::ops::Range<usize>| bars.clone().any(|bar| !empty[bar]);
        let step = if length >= 2 && music(bar..bar + length) {
            out.push(Passage {
                first_bar: number(bar + 1),
                last_bar: number(bar + length),
                same_as: number(earlier + 1),
            });
            length
        } else {
            1
        };
        for (seen, content) in contents.iter().enumerate().skip(bar).take(step) {
            places.entry(*content).or_default().push(seen);
        }
        bar += step;
    }
    out
}
