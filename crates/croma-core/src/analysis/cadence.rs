//! Where phrases end, and how.

use crate::analysis::chord::{Chord, ChordQuality};
use crate::analysis::harmony::ChordSpan;
use crate::analysis::key::Key;
use crate::analysis::music::Music;
use crate::analysis::roman::same_sound;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CadenceKind {
    /// V to I, both in root position, the tonic on top.
    PerfectAuthentic,
    /// V to I, but inverted or without the tonic on top.
    ImperfectAuthentic,
    /// Ends on V.
    Half,
    /// V to vi.
    Deceptive,
    /// IV to I.
    Plagal,
}

impl CadenceKind {
    /// `PAC`, `IAC`, `HC`, `DC` or `PC`.
    pub fn abbreviation(self) -> &'static str {
        match self {
            Self::PerfectAuthentic => "PAC",
            Self::ImperfectAuthentic => "IAC",
            Self::Half => "HC",
            Self::Deceptive => "DC",
            Self::Plagal => "PC",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cadence {
    /// The bar its last chord starts in, from 1.
    pub bar: u32,
    pub kind: CadenceKind,
    pub key: Key,
}

/// How strongly the notation says a phrase ends while a chord that lasts
/// `[start, end)` sounds, or right after it.
fn rest_after(music: &Music, start: i64, end: i64) -> u32 {
    let first = music.breaks.partition_point(|(at, _)| *at <= start);
    music.breaks[first..]
        .iter()
        .take_while(|(at, _)| *at <= end)
        .map(|(_, strength)| *strength)
        .max()
        .unwrap_or(0)
}

/// The highest tone at the end of a stretch of the music.
fn ends_on_tonic(music: &Music, start: i64, end: i64, key: Key) -> bool {
    music
        .sounds
        .iter()
        .filter(|sound| sound.start < end && sound.end > start)
        .max_by_key(|sound| (sound.start <= start, sound.height))
        .is_some_and(|sound| same_sound(sound.tone, key.tonic))
}

pub(crate) fn cadences(music: &Music, chords: &[ChordSpan], times: &[(i64, i64)]) -> Vec<Cadence> {
    let mut out: Vec<Cadence> = Vec::new();
    for index in 1..chords.len() {
        let (before, after) = (&chords[index - 1], &chords[index]);
        let (start, end) = times[index];
        if times[index - 1].1 != start || same_sound(before.chord.root, after.chord.root) {
            continue;
        }
        // The key it arrives in; an applied dominant is no cadence.
        let key = after.key;
        let rest = rest_after(music, start, end);
        let strong = music.bars[music.bar_at(start)].strength(start) < 2;
        let Some(kind) = kind_of(before.chord, after.chord, key, rest, strong) else {
            continue;
        };
        let kind = match kind {
            CadenceKind::PerfectAuthentic if !ends_on_tonic(music, start, end, key) => {
                CadenceKind::ImperfectAuthentic
            }
            kind => kind,
        };
        out.push(Cadence {
            bar: after.bar,
            kind,
            key,
        });
    }
    out
}

fn kind_of(before: Chord, after: Chord, key: Key, rest: u32, strong: bool) -> Option<CadenceKind> {
    use ChordQuality as Q;
    let degree = |chord: Chord| (chord.root.pitch_class() + 12 - key.tonic.pitch_class()) % 12;
    let is_dominant = |chord: Chord| {
        degree(chord) == 7 && (chord.quality == Q::Major || chord.quality.is_dominant_seventh())
    };
    let root = |chord: Chord| chord.inversion() == Some(0);
    let triad = matches!(after.quality, Q::Major | Q::Minor);
    let leading = degree(before) == 11
        && matches!(
            before.quality,
            Q::Diminished | Q::Diminished7 | Q::HalfDiminished7
        );
    match degree(after) {
        _ if rest == 0 => None,
        0 if is_dominant(before) && triad && root(after) => Some(if root(before) && strong {
            CadenceKind::PerfectAuthentic
        } else {
            CadenceKind::ImperfectAuthentic
        }),
        0 if leading && triad && root(after) && rest > 1 => Some(CadenceKind::ImperfectAuthentic),
        0 if degree(before) == 5 && triad && root(after) && root(before) && rest > 1 => {
            Some(CadenceKind::Plagal)
        }
        8 | 9 if is_dominant(before) && root(before) && root(after) && triad => {
            Some(CadenceKind::Deceptive)
        }
        7 if after.quality == Q::Major && root(after) && strong => Some(CadenceKind::Half),
        _ => None,
    }
}
