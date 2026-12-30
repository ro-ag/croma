//! Keys, chords and cadences of a score, and their one-line-a-bar text.

use std::fmt::Write as _;

use crate::Score;
use crate::analysis::bar_ranges;
use crate::analysis::cadence::{Cadence, cadences};
use crate::analysis::chord::Chord;
use crate::analysis::key::{Key, Region, regions};
use crate::analysis::music::{Music, music};
use crate::analysis::roman::numeral;
use crate::analysis::segment::{Segment, segments, with_symbols};

/// What [`analyze_harmony`] listens to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HarmonyOptions {
    /// Only the voices with these ids; every pitched voice when empty.
    pub voices: Vec<String>,
}

impl HarmonyOptions {
    pub fn voices(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.voices = ids.into_iter().map(Into::into).collect();
        self
    }
}

/// A stretch of bars in one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySpan {
    /// From 1; a pickup is bar 0.
    pub first_bar: u32,
    pub last_bar: u32,
    pub key: Key,
    /// A key that fits the same bars about as well.
    pub alternative: Option<Key>,
}

/// A chord and where it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct ChordSpan {
    /// The bar it starts in, from 1; a pickup is bar 0.
    pub bar: u32,
    /// The beat it starts on, from 1; 2.5 is halfway through the second.
    pub beat: f64,
    /// The bar it last sounds in.
    pub last_bar: u32,
    pub chord: Chord,
    /// The key it is read in.
    pub key: Key,
    /// Its Roman numeral there: `V65/V`, `iiø7`, `Ger+6`.
    pub numeral: String,
    /// The score writes it as a chord symbol; it was not worked out.
    pub written: bool,
    /// The notes allow another reading, or this one leaves many unexplained.
    pub uncertain: bool,
    /// The next best chord, when `uncertain`.
    pub alternative: Option<Chord>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HarmonyAnalysis {
    /// How many there are, a pickup included.
    pub bars: u32,
    pub keys: Vec<KeySpan>,
    pub chords: Vec<ChordSpan>,
    pub cadences: Vec<Cadence>,
    /// Nothing sounds together and no chord is written: the chords are only
    /// what the tune implies.
    pub implied: bool,
}

/// Works out the keys, chords and cadences of `score`.
pub fn analyze_harmony(score: &Score, options: &HarmonyOptions) -> HarmonyAnalysis {
    let music = music(score, &options.voices);
    if music.bars.is_empty() {
        return HarmonyAnalysis::default();
    }
    // The chords tell the keys, and the keys settle the doubtful chords.
    let first = with_symbols(&music, segments(&music, &[]));
    let keys = regions(&music, &first);
    let found = with_symbols(&music, segments(&music, &keys));
    let keys = regions(&music, &found);
    let chords = spans(&music, &found, &keys);
    let times: Vec<(i64, i64)> = found
        .iter()
        .map(|segment| (segment.start, segment.end))
        .collect();
    let mut analysis = HarmonyAnalysis {
        bars: number(music.bars.len()),
        keys: keys
            .iter()
            .map(|region| KeySpan {
                first_bar: number(region.first + 1),
                last_bar: number(region.last + 1),
                key: region.key,
                alternative: region.rival,
            })
            .collect(),
        cadences: cadences(&music, &chords, &times),
        implied: music.alone && !chords.iter().any(|chord| chord.written),
        chords,
    };
    if music.bars[0].offset > 0 {
        let keys =
            (analysis.keys.iter_mut()).flat_map(|key| [&mut key.first_bar, &mut key.last_bar]);
        let chords =
            (analysis.chords.iter_mut()).flat_map(|chord| [&mut chord.bar, &mut chord.last_bar]);
        let cadences = analysis.cadences.iter_mut().map(|cadence| &mut cadence.bar);
        for bar in keys.chain(chords).chain(cadences) {
            *bar = bar.saturating_sub(1);
        }
    }
    analysis
}

fn number(bar: usize) -> u32 {
    u32::try_from(bar).unwrap_or(u32::MAX)
}

fn spans(music: &Music, found: &[Segment], keys: &[Region]) -> Vec<ChordSpan> {
    let mut region = 0;
    found
        .iter()
        .enumerate()
        .map(|(index, segment)| {
            let bar = music.bar_at(segment.start);
            while region + 1 < keys.len() && keys[region].last < bar {
                region += 1;
            }
            let key = keys.get(region).map_or(Key::C_MAJOR, |region| region.key);
            let next = found.get(index + 1).map(|next| next.chord);
            let span = &music.bars[bar];
            let beat = (segment.start - span.start + span.offset) as f64 / span.beat as f64;
            ChordSpan {
                bar: number(bar + 1),
                beat: beat + 1.0,
                last_bar: number(music.bar_at(segment.end - 1) + 1),
                chord: segment.chord,
                key,
                numeral: numeral(segment.chord, key, next),
                written: segment.written,
                uncertain: segment.uncertain,
                alternative: segment.rival,
            }
        })
        .collect()
}

fn beat_text(beat: f64) -> String {
    let rounded = (beat * 100.0).round() / 100.0;
    format!("{rounded}")
}

impl HarmonyAnalysis {
    /// The first bar is a pickup, and has the number 0.
    pub fn pickup(&self) -> bool {
        self.keys.first().is_some_and(|key| key.first_bar == 0)
    }

    /// The number of the last bar.
    pub fn last_bar(&self) -> u32 {
        self.bars.saturating_sub(u32::from(self.pickup()))
    }

    /// The bars from `first` to `last` (both included) as compact text: keys,
    /// one entry a bar with its chords and numerals, cadences, and the bars
    /// worth a second look.
    pub fn to_text(&self, first: u32, last: u32) -> String {
        let inside = |bar: u32| (first..=last).contains(&bar);
        let mut out = String::from("keys:");
        for (index, key) in self
            .keys
            .iter()
            .filter(|key| key.first_bar <= last && key.last_bar >= first)
            .enumerate()
        {
            let bars =
                bar_ranges(key.first_bar.max(first)..=key.last_bar.min(last).min(self.last_bar()));
            let _ = write!(
                out,
                "{} {bars} {}",
                if index > 0 { ";" } else { "" },
                key.key
            );
            if let Some(other) = key.alternative {
                let _ = write!(out, " (or {other})");
            }
        }
        out.push('\n');
        if self.implied {
            out.push_str("one line, no chords: these are the ones it implies\n");
        }
        for (first, last, text) in self.lines(first, last) {
            let _ = writeln!(out, "{}: {text}", bar_ranges(first..=last));
        }
        let cadences: Vec<String> = self
            .cadences
            .iter()
            .filter(|cadence| inside(cadence.bar))
            .map(|cadence| {
                format!(
                    "{} {} {}",
                    cadence.bar,
                    cadence.kind.abbreviation(),
                    cadence.key
                )
            })
            .collect();
        if !cadences.is_empty() {
            let _ = writeln!(out, "cadences: {}", cadences.join("; "));
        }
        let doubtful: Vec<u32> = self
            .chords
            .iter()
            .filter(|chord| chord.uncertain && inside(chord.bar))
            .map(|chord| chord.bar)
            .collect();
        if !doubtful.is_empty() {
            let _ = writeln!(out, "uncertain bars (?): {}", bar_ranges(doubtful));
        }
        out
    }

    /// What each bar says; bars that say the same as the one before share an
    /// entry.
    fn lines(&self, first: u32, last: u32) -> Vec<(u32, u32, String)> {
        let mut lines: Vec<(u32, u32, String)> = Vec::new();
        let mut next = self.chords.partition_point(|chord| chord.last_bar < first);
        for bar in first.max(u32::from(!self.pickup()))..=last.min(self.last_bar()) {
            let mut text = String::new();
            let mut held = None;
            let from = next;
            while let Some(chord) = self.chords.get(next).filter(|chord| chord.bar <= bar) {
                if chord.last_bar > bar {
                    held = Some(next);
                    break;
                }
                next += 1;
            }
            let to = held.map_or(next, |held| held + 1);
            for chord in self.chords[from..to]
                .iter()
                .filter(|chord| chord.last_bar >= bar)
            {
                if !text.is_empty() {
                    text.push_str(", ");
                }
                if chord.bar == bar && chord.beat > 1.0 {
                    let _ = write!(text, "b{} ", beat_text(chord.beat));
                }
                let _ = write!(text, "{} {}", chord.chord, chord.numeral);
                if chord.uncertain {
                    text.push('?');
                    if let Some(other) = chord.alternative {
                        let _ = write!(text, "(or {other})");
                    }
                }
            }
            if text.is_empty() {
                text.push('-');
            }
            match lines.last_mut() {
                Some((_, end, same)) if *same == text => *end = bar,
                _ => lines.push((bar, bar, text)),
            }
        }
        lines
    }
}
