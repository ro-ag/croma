//! Which chord sounds when.
//!
//! The music is cut at beats (and between them) into the stretches that read
//! best as one chord each: a chord earns what it explains, pays for what it
//! does not and for the tones it lacks, and every change of chord has a price,
//! higher between beats than on them. The best cut of the whole piece is found
//! exactly, by dynamic programming.

use crate::analysis::chord::{Chord, ChordQuality, Tone};
use crate::analysis::key::Region;
use crate::analysis::music::{Bar, Music, Sound};

/// One chord and the time it takes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Segment {
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) chord: Chord,
    /// Written over the music as a chord symbol.
    pub(crate) written: bool,
    /// The next best reading on another root.
    pub(crate) rival: Option<Chord>,
    pub(crate) uncertain: bool,
}

/// The longest stretch read as one chord in one go, in slices; longer ones
/// are joined afterwards.
const LONGEST: usize = 16;
/// Slices looked at, at most: a bound for absurd input.
const MAX_SLICES: usize = 100_000;
/// What a change of chord costs on a downbeat, mid-bar, on a beat, and
/// between beats.
const CHANGE: [f64; 4] = [0.25, 0.32, 0.42, 0.85];

/// The same for a tune on its own, whose notes imply about one chord a bar.
const CHANGE_ALONE: [f64; 4] = [0.35, 0.8, 2.5, 4.0];

#[derive(Debug, Clone, Copy)]
struct Slice {
    start: i64,
    end: i64,
    strength: usize,
    /// How much of the slice, in beats, each pitch class takes up.
    heard: [f64; 12],
    /// The same for the lowest note.
    bass: [f64; 12],
    /// The bar it is in.
    bar: usize,
}

impl Slice {
    fn is_silent(&self) -> bool {
        self.heard.iter().all(|weight| *weight <= 0.0)
    }
}

fn slices(music: &Music) -> Vec<Slice> {
    let mut out = Vec::new();
    // Sounds are sorted by start; those that may still sound are kept.
    let mut waiting = music.sounds.iter().peekable();
    let mut sounding: Vec<&Sound> = Vec::new();
    for (index, bar) in music.bars.iter().enumerate() {
        let step = (bar.beat / if bar.compound { 3 } else { 2 }).max(1);
        let mut start = bar.start;
        let bar_end = bar.start + bar.len;
        while start < bar_end {
            if out.len() >= MAX_SLICES {
                return out;
            }
            let end = (start + step).min(bar_end);
            sounding.retain(|sound| sound.end > start);
            while let Some(sound) = waiting.next_if(|sound| sound.start < end) {
                sounding.push(sound);
            }
            out.push(slice(&sounding, start, end, bar, index));
            start = end;
        }
    }
    out
}

fn slice(sounding: &[&Sound], start: i64, end: i64, bar: &Bar, index: usize) -> Slice {
    let mut heard = [0.0_f64; 12];
    let mut bass = [0.0_f64; 12];
    let mut lowest: Option<(i32, usize)> = None;
    let mut voices = 0;
    for sound in sounding {
        let inside = sound.end.min(end) - sound.start.max(start);
        if inside <= 0 {
            continue;
        }
        voices += 1;
        let class = sound.tone.pitch_class();
        let share = inside as f64 / (end - start) as f64;
        // A doubled tone counts a little more, not twice.
        let weight = share * sound.weight;
        heard[class] = heard[class].max(weight) + 0.15 * heard[class].min(weight);
        if lowest.is_none_or(|(height, _)| sound.height < height) {
            lowest = Some((sound.height, class));
        }
    }
    let beats = (end - start) as f64 / bar.beat as f64;
    let total: f64 = heard.iter().sum();
    if total > 0.0 {
        for weight in &mut heard {
            *weight *= beats / total.max(1.0);
        }
    }
    if let Some((_, class)) = lowest {
        // One note at a time makes a weaker bass.
        bass[class] = beats * if voices > 1 { 1.0 } else { 0.35 };
    }
    Slice {
        start,
        end,
        strength: bar.strength(start),
        heard,
        bass,
        bar: index,
    }
}

/// How plausible a kind of chord is before any note is heard, and what
/// lacking its third, fifth and seventh costs it.
fn expectations(quality: ChordQuality) -> (f64, [f64; 5]) {
    use ChordQuality as Q;
    match quality {
        Q::Major | Q::Minor => (0.0, [0.5, 0.4, 0.06, 0.0, 0.0]),
        Q::Dominant7 => (-0.06, [0.5, 0.35, 0.06, 0.6, 0.0]),
        Q::Minor7 => (-0.14, [0.6, 0.4, 0.1, 0.6, 0.0]),
        Q::Major7 => (-0.18, [0.6, 0.4, 0.1, 0.6, 0.0]),
        Q::HalfDiminished7 => (-0.14, [0.6, 0.4, 0.5, 0.6, 0.0]),
        Q::Diminished7 => (-0.1, [0.5, 0.4, 0.5, 0.5, 0.0]),
        Q::Diminished => (-0.18, [0.6, 0.4, 0.5, 0.0, 0.0]),
        Q::Dominant9 | Q::DominantFlat9 => (-0.26, [0.7, 0.5, 0.1, 0.6, 0.6]),
        Q::Augmented | Q::Dominant7Flat5 => (-0.4, [0.6, 0.6, 0.6, 0.6, 0.0]),
        Q::Suspended4 => (-0.42, [0.6, 0.6, 0.5, 0.0, 0.0]),
    }
}

/// The parts of a stretch's score that do not depend on the chord.
struct Heard {
    pitches: [f64; 12],
    bass: [f64; 12],
    beats: f64,
}

/// What a chord on `root` earns for a stretch.
fn score(heard: &Heard, root: usize, quality: ChordQuality, key: Option<&KeyTones>) -> f64 {
    let total: f64 = heard.pitches.iter().sum();
    let (prior, lacking) = expectations(quality);
    let mut inside = 0.0;
    let mut lacks = 0.0;
    let mut bass = 0.0;
    let mut in_key = true;
    for (place, fifths) in quality.fifths().iter().enumerate() {
        let class = (root as i32 + fifths * 7).rem_euclid(12) as usize;
        inside += heard.pitches[class];
        if heard.pitches[class] < 0.03 * total {
            lacks += lacking[place];
        }
        bass += heard.bass[class] * [0.4, 0.2, 0.05, 0.1, -0.2][place] + heard.bass[class] * 0.3;
        in_key &= key.is_none_or(|key| key.tones[class]);
    }
    bass -= 0.3 * heard.bass.iter().sum::<f64>();
    let weight = heard.beats.min(1.5);
    let home = if key.is_some() && in_key {
        0.12 * heard.beats.min(4.0)
    } else {
        0.0
    };
    inside - (total - inside) + (prior - lacks) * weight + bass.clamp(-1.0, 1.0) * 0.8 + home
}

/// The pitch classes of a key.
struct KeyTones {
    tones: [bool; 12],
    tonic: usize,
}

/// What a chord earns when a tune implies it and nothing plays it: the plain
/// chords of the key, the tonic, dominant and subdominant before others.
fn score_alone(heard: &Heard, root: usize, quality: ChordQuality, key: Option<&KeyTones>) -> f64 {
    use ChordQuality as Q;
    let prior = match quality {
        Q::Major | Q::Minor => 0.0,
        Q::Dominant7 => -0.2,
        _ => return f64::NEG_INFINITY,
    };
    let mut place = 0.0;
    if let Some(key) = key {
        let class = |fifths: &i32| (root as i32 + fifths * 7).rem_euclid(12) as usize;
        place = match (root + 12 - key.tonic) % 12 {
            _ if !quality
                .fifths()
                .iter()
                .map(class)
                .all(|class| key.tones[class]) =>
            {
                -0.3
            }
            0 => 0.35,
            7 => 0.3,
            5 => 0.2,
            _ => 0.0,
        };
    }
    score(heard, root, quality, None) + (prior + place) * heard.beats.min(4.0)
}

fn key_tones(regions: &[Region], bar: usize) -> Option<KeyTones> {
    let region = regions
        .iter()
        .find(|region| (region.first..=region.last).contains(&bar))?;
    let mut tones = [false; 12];
    for place in -12..=12 {
        let tone = Tone(region.key.tonic.0 + place);
        if region.key.has(tone) {
            tones[tone.pitch_class()] = true;
        }
    }
    Some(KeyTones {
        tones,
        tonic: region.key.tonic.pitch_class(),
    })
}

/// The chords of the music. `regions` are the keys, once known.
pub(crate) fn segments(music: &Music, regions: &[Region]) -> Vec<Segment> {
    let slices = slices(music);
    let mut out = Vec::new();
    for run in slices.split(Slice::is_silent) {
        if !run.is_empty() {
            read_run(music, run, regions, &mut out);
        }
    }
    out
}

fn read_run(music: &Music, run: &[Slice], regions: &[Region], out: &mut Vec<Segment>) {
    // `best[end]`: the best reading of the run up to `end`, and the start and
    // chord of its last stretch.
    let mut best = vec![(f64::NEG_INFINITY, 0_usize, 0_usize, ChordQuality::Major); run.len() + 1];
    best[0].0 = 0.0;
    let mut keys: Option<(usize, Option<KeyTones>)> = None;
    let (score, change) = manner(music);
    for end in 1..=run.len() {
        let bar = run[end - 1].bar;
        if keys.as_ref().is_none_or(|(known, _)| *known != bar) {
            keys = Some((bar, key_tones(regions, bar)));
        }
        let key = keys.as_ref().and_then(|(_, key)| key.as_ref());
        let mut heard = Heard {
            pitches: [0.0; 12],
            bass: [0.0; 12],
            beats: 0.0,
        };
        for start in (end.saturating_sub(LONGEST)..end).rev() {
            add(&mut heard, music, &run[start]);
            let before = best[start].0 - change[run[start].strength];
            for (root, quality) in readings() {
                let total = before + score(&heard, root, quality, key);
                if total > best[end].0 {
                    best[end] = (total, start, root, quality);
                }
            }
        }
    }
    let mut cuts = Vec::new();
    let mut end = run.len();
    while end > 0 {
        let (_, start, root, quality) = best[end];
        cuts.push((start, end, root, quality));
        end = start;
    }
    cuts.reverse();
    // The same chord over a long stretch was read in pieces.
    let mut joined: Vec<(usize, usize, usize, ChordQuality)> = Vec::new();
    for cut in cuts {
        match joined.last_mut() {
            Some(last)
                if (last.2, last.3) == (cut.2, cut.3)
                    && (music.alone
                        || bass_of(music, run, last.0, last.1)
                            == bass_of(music, run, cut.0, cut.1)) =>
            {
                last.1 = cut.1;
            }
            _ => joined.push(cut),
        }
    }
    for (start, end, root, quality) in joined {
        out.push(settle(music, run, (start, end), (root, quality), regions));
    }
}

type Score = fn(&Heard, usize, ChordQuality, Option<&KeyTones>) -> f64;

/// How to read the music: as chords, or as a tune on its own.
fn manner(music: &Music) -> (Score, [f64; 4]) {
    if music.alone {
        (score_alone, CHANGE_ALONE)
    } else {
        (score, CHANGE)
    }
}

fn readings() -> impl Iterator<Item = (usize, ChordQuality)> {
    (0..12).flat_map(|root| {
        ChordQuality::ALL
            .into_iter()
            .map(move |quality| (root, quality))
    })
}

fn add(heard: &mut Heard, music: &Music, slice: &Slice) {
    for class in 0..12 {
        heard.pitches[class] += slice.heard[class];
        heard.bass[class] += slice.bass[class];
    }
    heard.beats += (slice.end - slice.start) as f64 / music.bars[slice.bar].beat as f64;
}

/// The sounds of `[from, to)`.
fn sounds_in(music: &Music, from: i64, to: i64) -> impl Iterator<Item = &Sound> {
    let last = music.sounds.partition_point(|sound| sound.start < to);
    // No note is longer than its bar.
    let reach = music.bars[music.bar_at(from)].start;
    let first = music.sounds.partition_point(|sound| sound.start < reach);
    music.sounds[first..last]
        .iter()
        .filter(move |sound| sound.end > from)
}

/// The tone a stretch stands on: low, held, and there from the start.
fn bass_of(music: &Music, run: &[Slice], start: usize, end: usize) -> Option<Tone> {
    let (from, to) = (run[start].start, run[end - 1].end);
    let lowest = sounds_in(music, from, to).map(|sound| sound.height).min()?;
    let mut tones: Vec<(Tone, f64)> = Vec::new();
    for sound in sounds_in(music, from, to).filter(|sound| sound.height <= lowest + 12) {
        let under = sounds_in(music, sound.start.max(from), sound.end.min(to))
            .any(|other| other.height < sound.height);
        if under {
            continue;
        }
        let held = (sound.end.min(to) - sound.start.max(from)) as f64 / (to - from) as f64;
        let mut weight = held * sound.weight;
        if sound.start <= from {
            weight += 0.4;
        }
        if sound.height == lowest {
            weight += 0.3;
        }
        match tones.iter_mut().find(|(tone, _)| *tone == sound.tone) {
            Some((_, sum)) => *sum += weight,
            None => tones.push((sound.tone, weight)),
        }
    }
    tones
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(tone, _)| tone)
}

/// Spells a reading as the notes are written, and weighs it against the
/// next best.
fn settle(
    music: &Music,
    run: &[Slice],
    (start, end): (usize, usize),
    (root, quality): (usize, ChordQuality),
    regions: &[Region],
) -> Segment {
    let (from, to) = (run[start].start, run[end - 1].end);
    let mut written: Vec<(Tone, f64)> = Vec::new();
    for sound in sounds_in(music, from, to) {
        let held = (sound.end.min(to) - sound.start.max(from)) as f64 * sound.weight;
        match written.iter_mut().find(|(tone, _)| *tone == sound.tone) {
            Some((_, sum)) => *sum += held,
            None => written.push((sound.tone, held)),
        }
    }
    let bar = &music.bars[run[start].bar];
    let spell = |class: usize| {
        written
            .iter()
            .filter(|(tone, _)| tone.pitch_class() == class)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(
                Tone::near(class, bar.signature.fifths() + 2),
                |(tone, _)| *tone,
            )
    };
    // A diminished seventh is the same four keys from any of its tones; its
    // root is the one the spelling stacks thirds on.
    let root = if quality == ChordQuality::Diminished7 {
        (0..4)
            .map(|third| spell((root + 3 * third) % 12))
            .max_by_key(|tone| {
                let stack = quality.fifths().iter().filter(|fifths| {
                    let wanted = Tone(tone.0 + **fifths);
                    written.iter().any(|(tone, _)| *tone == wanted)
                });
                (stack.count(), tone.0)
            })
            .unwrap_or(Tone(0))
    } else {
        spell(root)
    };
    // A lone line has a lowest note but no bass.
    let bass = bass_of(music, run, start, end)
        .filter(|_| !music.alone)
        .unwrap_or(root);
    let mut heard = Heard {
        pitches: [0.0; 12],
        bass: [0.0; 12],
        beats: 0.0,
    };
    for slice in &run[start..end] {
        add(&mut heard, music, slice);
    }
    let key = key_tones(regions, run[start].bar);
    let class = root.pitch_class();
    let (score, _) = manner(music);
    let ours = score(&heard, class, quality, key.as_ref());
    let rival = readings()
        .filter(|(other, _)| *other != class)
        // The same tones under another name are the same chord.
        .filter(|(_, other)| {
            !(quality == ChordQuality::Diminished7 && *other == ChordQuality::Diminished7)
        })
        .map(|(other, quality)| {
            let score = score(&heard, other, quality, key.as_ref());
            (other, quality, score)
        })
        .max_by(|a, b| a.2.total_cmp(&b.2));
    let beats = heard.beats.max(0.5);
    let total: f64 = heard.pitches.iter().sum();
    let explained: f64 = quality
        .fifths()
        .iter()
        .map(|fifths| heard.pitches[(class as i32 + fifths * 7).rem_euclid(12) as usize])
        .sum();
    let close = rival.is_some_and(|(_, _, score)| (ours - score) / beats.min(4.0) < 0.1);
    let uncertain = close || (!music.alone && explained < 0.62 * total);
    Segment {
        start: from,
        end: to,
        chord: Chord {
            root,
            quality,
            bass,
        },
        written: false,
        rival: rival.filter(|_| uncertain).map(|(root, quality, _)| Chord {
            root: spell(root),
            quality,
            bass,
        }),
        uncertain,
    }
}

/// The chords a lead sheet writes over its tune: each lasts until the next.
/// Before the first, and where the text is no chord, `found` stands.
pub(crate) fn with_symbols(music: &Music, found: Vec<Segment>) -> Vec<Segment> {
    let symbols: Vec<(i64, Option<Chord>)> = music
        .symbols
        .iter()
        .map(|(at, text)| (*at, Chord::parse(text)))
        .collect();
    let Some(first) = symbols
        .iter()
        .find(|(_, chord)| chord.is_some())
        .map(|(at, _)| *at)
    else {
        return found;
    };
    let found_in = |from: i64, to: i64| {
        (found.iter())
            .filter(move |segment| segment.start < to && segment.end > from)
            .map(move |segment| Segment {
                start: segment.start.max(from),
                end: segment.end.min(to),
                ..segment.clone()
            })
    };
    let mut out: Vec<Segment> = found_in(0, first).collect();
    for (index, (start, chord)) in symbols.iter().enumerate() {
        let end = symbols.get(index + 1).map_or(music.end(), |(at, _)| *at);
        if *start >= end {
            continue;
        }
        let Some(chord) = *chord else {
            if *start > first {
                out.extend(found_in(*start, end));
            }
            continue;
        };
        match out.last_mut() {
            Some(last) if last.written && last.chord == chord && last.end == *start => {
                last.end = end;
            }
            _ => out.push(Segment {
                start: *start,
                end,
                chord,
                written: true,
                rival: None,
                uncertain: false,
            }),
        }
    }
    out
}
