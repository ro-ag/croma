//! Tones by their place on the line of fifths, and the chords they form.

use std::fmt;

/// A note name without its octave, as its distance in fifths from C: F is -1,
/// G is 1, B flat is -2, F sharp is 6. Keeps F sharp and G flat apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tone(pub i32);

impl Tone {
    pub(crate) fn from_step(step: char, alter: i32) -> Option<Self> {
        let natural = "FCGDAEB".find(step.to_ascii_uppercase())? as i32 - 1;
        Some(Self(natural + 7 * alter))
    }

    /// Semitones above C, 0 to 11.
    pub fn pitch_class(self) -> usize {
        (self.0 * 7).rem_euclid(12) as usize
    }

    /// The spelling of `pitch_class` nearest to `center` on the line of
    /// fifths.
    pub(crate) fn near(pitch_class: usize, center: i32) -> Self {
        let base = (pitch_class as i32 * 7).rem_euclid(12);
        let turns = (center - base + 6).div_euclid(12);
        Self(base + 12 * turns)
    }

    /// Reads a note name at the start of `text` (`Bb`, `F#`) and returns what
    /// follows it.
    pub(crate) fn parse(text: &str) -> Option<(Self, &str)> {
        let mut chars = text.chars();
        let step = chars.next().filter(|step| matches!(step, 'A'..='G'))?;
        let mut rest = chars.as_str();
        let mut alter = 0;
        while alter > -2 && alter < 2 {
            let sign = rest.chars().next();
            alter += match sign {
                Some('#' | '♯') => 1,
                Some('b' | '♭') => -1,
                _ => break,
            };
            rest = &rest[sign.map_or(0, char::len_utf8)..];
        }
        Some((Self::from_step(step, alter)?, rest))
    }
}

impl fmt::Display for Tone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let place = self.0 + 1;
        let step = ["F", "C", "G", "D", "A", "E", "B"][place.rem_euclid(7) as usize];
        let alter = place.div_euclid(7);
        let sign = if alter < 0 { "b" } else { "#" };
        write!(f, "{step}{}", sign.repeat(alter.unsigned_abs() as usize))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    Dominant9,
    DominantFlat9,
    /// Two whole-tone-apart major thirds (C E Gb Bb), as in the French sixth.
    Dominant7Flat5,
    Suspended4,
}

impl ChordQuality {
    pub(crate) const ALL: [Self; 13] = [
        Self::Major,
        Self::Minor,
        Self::Diminished,
        Self::Augmented,
        Self::Dominant7,
        Self::Major7,
        Self::Minor7,
        Self::HalfDiminished7,
        Self::Diminished7,
        Self::Dominant9,
        Self::DominantFlat9,
        Self::Dominant7Flat5,
        Self::Suspended4,
    ];

    /// The chord's tones above its root, in fifths: root, third (or fourth),
    /// fifth, then the seventh and ninth it has.
    pub(crate) fn fifths(self) -> &'static [i32] {
        match self {
            Self::Major => &[0, 4, 1],
            Self::Minor => &[0, -3, 1],
            Self::Diminished => &[0, -3, -6],
            Self::Augmented => &[0, 4, 8],
            Self::Dominant7 => &[0, 4, 1, -2],
            Self::Major7 => &[0, 4, 1, 5],
            Self::Minor7 => &[0, -3, 1, -2],
            Self::HalfDiminished7 => &[0, -3, -6, -2],
            Self::Diminished7 => &[0, -3, -6, -9],
            Self::Dominant9 => &[0, 4, 1, -2, 2],
            Self::DominantFlat9 => &[0, 4, 1, -2, -5],
            Self::Dominant7Flat5 => &[0, 4, -6, -2],
            Self::Suspended4 => &[0, -1, 1],
        }
    }

    /// What is written after the root: `m7`, `dim`, nothing for a major triad.
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::Dominant9 => "9",
            Self::DominantFlat9 => "7b9",
            Self::Dominant7Flat5 => "7b5",
            Self::Suspended4 => "sus4",
        }
    }

    pub(crate) fn has_seventh(self) -> bool {
        self.fifths().len() > 3
    }

    /// A major third and a minor seventh.
    pub(crate) fn is_dominant_seventh(self) -> bool {
        matches!(
            self,
            Self::Dominant7 | Self::Dominant9 | Self::DominantFlat9 | Self::Dominant7Flat5
        )
    }

    /// Reads what a chord symbol writes after its root. What it does not
    /// know (`add9`, `13`) falls back to the triad or seventh it colours.
    fn from_symbol(text: &str) -> Option<Self> {
        let text = text.trim().replace(['(', ')', ' '], "");
        let (kind, text) = split_quality(&text);
        if !is_extension(text) {
            return None;
        }
        let starts = |names: &[&str]| names.iter().any(|name| text.starts_with(name));
        let has = |digit: char| text.contains(digit);
        let seventh = has('7') || has('9') || text.contains("11") || text.contains("13");
        let flat_five = ["b5", "-5", "♭5"].iter().any(|name| text.contains(name));
        Some(match kind {
            Some(Self::Diminished) if seventh => Self::Diminished7,
            Some(kind @ (Self::Diminished | Self::HalfDiminished7 | Self::Augmented)) => kind,
            _ if text.contains("sus") => Self::Suspended4,
            Some(Self::Major) if seventh => Self::Major7,
            Some(Self::Minor) => match (seventh, flat_five) {
                (true, true) => Self::HalfDiminished7,
                (true, false) => Self::Minor7,
                (false, true) => Self::Diminished,
                (false, false) => Self::Minor,
            },
            Some(kind) => kind,
            None if starts(&["7", "9", "11", "13"]) => {
                if flat_five {
                    Self::Dominant7Flat5
                } else if text.contains("b9") {
                    Self::DominantFlat9
                } else if starts(&["9"]) {
                    Self::Dominant9
                } else {
                    Self::Dominant7
                }
            }
            None => Self::Major,
        })
    }
}

/// The word or sign a chord symbol names its quality with, and what follows.
fn split_quality(text: &str) -> (Option<ChordQuality>, &str) {
    use ChordQuality as Q;
    // Longer names before the ones they begin with.
    const NAMES: [(&[&str], Q); 6] = [
        (&["diminished", "dim", "o", "°"], Q::Diminished),
        (&["ø", "0", "%"], Q::HalfDiminished7),
        (&["augmented", "aug", "+"], Q::Augmented),
        (&["^", "Δ"], Q::Major7),
        (&["major", "maj", "ma"], Q::Major),
        (&["minor", "min", "mi", "-"], Q::Minor),
    ];
    for (names, quality) in NAMES {
        for name in names {
            let found =
                (text.get(..name.len())).is_some_and(|start| start.eq_ignore_ascii_case(name));
            if found && !text.starts_with('O') {
                return (Some(quality), &text[name.len()..]);
            }
        }
    }
    // Only here does the case tell major from minor.
    match text.chars().next() {
        Some('M') => (Some(Q::Major), &text[1..]),
        Some('m') => (Some(Q::Minor), &text[1..]),
        _ => (None, text),
    }
}

/// Whether `text` is only what a chord symbol adds to its quality (`7b9`,
/// `add9`), and not the rest of a word such as "Dolce".
fn is_extension(mut text: &str) -> bool {
    const PARTS: [&str; 17] = [
        "sus", "add", "maj", "Maj", "omit", "no", "alt", "dom", "dim", "aug", "M", "b", "#", "♭",
        "♯", "/", ",",
    ];
    while let Some(first) = text.chars().next() {
        let part = PARTS.iter().find(|part| text.starts_with(**part));
        let length = match part {
            Some(part) => part.len(),
            None if first.is_ascii_digit() || matches!(first, '+' | '-') => 1,
            None => return false,
        };
        text = &text[length..];
    }
    true
}

/// A chord: its root, what is built on it, and the tone in the bass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chord {
    pub root: Tone,
    pub quality: ChordQuality,
    pub bass: Tone,
}

impl Chord {
    /// Reads a chord symbol as ABC writes it between quotes (`Bbm7/Db`).
    /// `None` for text that is not one (`N.C.`, a fingering).
    pub fn parse(symbol: &str) -> Option<Self> {
        let (root, rest) = Tone::parse(symbol.trim())?;
        let (body, bass) = match rest.rsplit_once('/') {
            Some((body, bass)) => match Tone::parse(bass.trim()) {
                Some((bass, "")) => (body, Some(bass)),
                _ => (rest, None),
            },
            None => (rest, None),
        };
        Some(Self {
            root,
            quality: ChordQuality::from_symbol(body)?,
            bass: bass.unwrap_or(root),
        })
    }

    pub(crate) fn tones(self) -> impl Iterator<Item = Tone> {
        let root = self.root.0;
        self.quality
            .fifths()
            .iter()
            .map(move |fifths| Tone(root + fifths))
    }

    /// 0 for root position, 1 for the third in the bass, and so on; `None`
    /// when the bass is not one of the chord's tones.
    pub fn inversion(self) -> Option<usize> {
        let bass = self.bass.pitch_class();
        self.tones().position(|tone| tone.pitch_class() == bass)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.root, self.quality.suffix())?;
        if self.bass.pitch_class() != self.root.pitch_class() {
            write!(f, "/{}", self.bass)?;
        }
        Ok(())
    }
}
