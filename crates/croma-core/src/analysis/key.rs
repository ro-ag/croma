//! Keys, and which one each bar is in.

use std::fmt;

use crate::analysis::chord::{ChordQuality, Tone};
use crate::analysis::music::Music;
use crate::analysis::segment::Segment;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub tonic: Tone,
    pub mode: Mode,
}

impl Key {
    pub(crate) const C_MAJOR: Self = Self {
        tonic: Tone(0),
        mode: Mode::Major,
    };

    /// Sharps (or flats, below zero) in the key's signature.
    pub fn fifths(self) -> i32 {
        match self.mode {
            Mode::Major => self.tonic.0,
            Mode::Minor => self.tonic.0 - 3,
        }
    }

    /// Whether `tone` is in the key; in minor, the raised sixth and seventh
    /// are too.
    pub(crate) fn has(self, tone: Tone) -> bool {
        let place = tone.0 - self.tonic.0;
        match self.mode {
            Mode::Major => (-1..=5).contains(&place),
            Mode::Minor => (-4..=2).contains(&place) || place == 3 || place == 5,
        }
    }

    fn index(self) -> usize {
        self.tonic.pitch_class() + if self.mode == Mode::Minor { 12 } else { 0 }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mode = match self.mode {
            Mode::Major => "",
            Mode::Minor => "m",
        };
        write!(f, "{}{mode}", self.tonic)
    }
}

/// How well each scale step, in semitones above the tonic, fits its key.
/// Rounded from common practice: tonic triad, then scale, then the rest.
const MAJOR_FIT: [f64; 12] = [
    0.45, -0.4, 0.05, -0.4, 0.3, 0.15, -0.35, 0.35, -0.4, 0.05, -0.4, 0.15,
];
const MINOR_FIT: [f64; 12] = [
    0.45, -0.4, 0.05, 0.3, -0.4, 0.15, -0.35, 0.35, 0.15, -0.25, -0.1, 0.15,
];

const KEYS: usize = 24;
/// What leaving a key costs, in bars that fit the new one clearly better.
const CHANGE: f64 = 1.5;

/// A stretch of bars in one key.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Region {
    pub(crate) first: usize,
    pub(crate) last: usize,
    pub(crate) key: Key,
    /// The next best key for the same bars, when it is about as good.
    pub(crate) rival: Option<Key>,
}

fn pitch_class(tonic: usize, root: Tone) -> usize {
    (root.pitch_class() + 12 - tonic) % 12
}

/// What a chord says for a key, by what it would be in it.
fn chord_fit(tonic: usize, minor: bool, segment: &Segment) -> f64 {
    use ChordQuality as Q;
    let quality = segment.chord.quality;
    let degree = pitch_class(tonic, segment.chord.root);
    let major = matches!(quality, Q::Major | Q::Major7 | Q::Suspended4);
    let minor_chord = matches!(quality, Q::Minor | Q::Minor7);
    match (degree, minor) {
        (0, false) if major => 0.4,
        (0, true) if minor_chord => 0.4,
        (7, _) if quality.is_dominant_seventh() => 0.4,
        (7, _) if major => 0.2,
        (11, _) if quality == Q::Diminished || quality == Q::Diminished7 => 0.25,
        (11, false) if quality == Q::HalfDiminished7 => 0.25,
        (2 | 9 | 4, false) if minor_chord => 0.1,
        (5, false) if major => 0.1,
        (5, true) if minor_chord => 0.1,
        (3 | 8 | 10, true) if major => 0.05,
        (2, true) if matches!(quality, Q::HalfDiminished7 | Q::Diminished) => 0.15,
        // Applied dominants and augmented sixths belong to many keys.
        _ if quality.is_dominant_seventh() || quality == Q::Diminished7 => -0.1,
        _ => -0.25,
    }
}

/// Which key each bar is in, as stretches.
pub(crate) fn regions(music: &Music, chords: &[Segment]) -> Vec<Region> {
    let count = music.bars.len();
    if count == 0 {
        return Vec::new();
    }
    let fits = bar_fits(music, chords);
    // The cheapest way through the bars that changes key only when it pays.
    let mut best = vec![[0.0_f64; KEYS]; count];
    let mut from = vec![[0_usize; KEYS]; count];
    best[0] = fits[0];
    for bar in 1..count {
        for key in 0..KEYS {
            let (previous, score) = (0..KEYS)
                .map(|other| (other, best[bar - 1][other] - change_cost(other, key)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap_or((key, 0.0));
            best[bar][key] = score + fits[bar][key];
            from[bar][key] = previous;
        }
    }
    let mut key = (0..KEYS)
        .max_by(|a, b| best[count - 1][*a].total_cmp(&best[count - 1][*b]))
        .unwrap_or(0);
    let mut path = vec![0; count];
    for bar in (0..count).rev() {
        path[bar] = key;
        key = from[bar][key];
    }
    let mut out: Vec<Region> = Vec::new();
    let mut first = 0;
    for bar in 0..count {
        if bar + 1 < count && path[bar + 1] == path[bar] {
            continue;
        }
        let center = music.bars[first].signature.fifths();
        let total = |key: usize| fits[first..=bar].iter().map(|fit| fit[key]).sum::<f64>();
        let ours = total(path[bar]);
        let bars = (bar + 1 - first) as f64;
        let rival = (0..KEYS)
            .filter(|key| *key != path[bar])
            .max_by(|a, b| total(*a).total_cmp(&total(*b)))
            .filter(|key| ours - total(*key) < 0.06 * bars.min(12.0));
        out.push(Region {
            first,
            last: bar,
            key: spelled(path[bar], center),
            rival: rival.map(|key| spelled(key, center)),
        });
        first = bar + 1;
    }
    out
}

fn spelled(index: usize, signature: i32) -> Key {
    let (mode, center) = if index < 12 {
        (Mode::Major, signature)
    } else {
        (Mode::Minor, signature + 3)
    };
    Key {
        tonic: Tone::near(index % 12, center),
        mode,
    }
}

fn change_cost(from: usize, to: usize) -> f64 {
    if from == to {
        return 0.0;
    }
    let sharps = |key: usize| {
        let tonic = (key % 12) as i32 * 7;
        if key < 12 { tonic } else { tonic - 3 }
    };
    let apart = (sharps(to) - sharps(from)).rem_euclid(12);
    CHANGE + 0.08 * f64::from(apart.min(12 - apart))
}

fn bar_fits(music: &Music, chords: &[Segment]) -> Vec<[f64; KEYS]> {
    let count = music.bars.len();
    let mut heard = vec![[0.0_f64; 12]; count];
    for sound in &music.sounds {
        let length = (sound.end - sound.start) as f64 * sound.weight;
        heard[music.bar_at(sound.start)][sound.tone.pitch_class()] += length;
    }
    let mut fits = vec![[0.0; KEYS]; count];
    for (bar, fit) in fits.iter_mut().enumerate() {
        let total: f64 = heard[bar].iter().sum();
        let signature = music.bars[bar].signature;
        for (key, fit) in fit.iter_mut().enumerate() {
            let table = if key < 12 { &MAJOR_FIT } else { &MINOR_FIT };
            if total > 0.0 {
                *fit = (0..12)
                    .map(|step| table[step] * heard[bar][(key + step) % 12] / total)
                    .sum();
            }
            let relative = spelled(key, signature.fifths()).fifths() == signature.fifths();
            if key == signature.index() && (music.bars[bar].named || relative) {
                *fit += if music.bars[bar].named { 0.15 } else { 0.08 };
            } else if relative {
                *fit += 0.06;
            }
        }
    }
    for (index, segment) in chords.iter().enumerate() {
        let first = music.bar_at(segment.start);
        let last = music.bar_at(segment.end - 1);
        // A dominant that resolves names its key.
        let next = chords.get(index + 1);
        for (bar, fit) in fits.iter_mut().enumerate().take(last + 1).skip(first) {
            let span = music.bars[bar];
            let inside = segment.end.min(span.start + span.len) - segment.start.max(span.start);
            let share = inside as f64 / span.len as f64;
            for (key, fit) in fit.iter_mut().enumerate() {
                *fit += share * chord_fit(key % 12, key >= 12, segment);
            }
        }
        if let Some(next) = next.filter(|next| {
            next.start == segment.end
                && segment.chord.quality.is_dominant_seventh()
                && pitch_class(segment.chord.root.pitch_class(), next.chord.root) == 5
        }) {
            let tonic = next.chord.root.pitch_class();
            let key = match next.chord.quality {
                ChordQuality::Major | ChordQuality::Major7 => Some(tonic),
                ChordQuality::Minor | ChordQuality::Minor7 => Some(tonic + 12),
                _ => None,
            };
            if let Some(key) = key {
                fits[music.bar_at(next.start)][key] += 0.4;
            }
        }
    }
    // Pieces begin in the key they are written in, and end on its tonic.
    let sounding = |bar: &usize| heard[*bar].iter().any(|weight| *weight > 0.0);
    if let Some(first) = (0..count).find(sounding) {
        let signature = music.bars[first].signature;
        for (key, fit) in fits[first].iter_mut().enumerate() {
            if spelled(key, signature.fifths()).fifths() == signature.fifths() {
                *fit += 0.4;
            }
        }
    }
    if let Some(last) = chords.last() {
        let bar = music.bar_at(last.start);
        let tonic = last.chord.root.pitch_class();
        use ChordQuality as Q;
        match last.chord.quality {
            Q::Minor | Q::Minor7 => fits[bar][tonic + 12] += 0.8,
            Q::Diminished | Q::Diminished7 | Q::HalfDiminished7 | Q::Augmented => {}
            _ => {
                fits[bar][tonic] += 0.8;
                // A minor piece may end on the major chord.
                fits[bar][tonic + 12] += 0.3;
            }
        }
    }
    fits
}
