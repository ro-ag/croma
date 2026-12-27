//! What a chord is called in its key.

use crate::analysis::chord::{Chord, ChordQuality, Tone};
use crate::analysis::key::{Key, Mode};

/// The Roman numeral of `chord` in `key`, with its inversion in figures.
/// `next` is the chord it goes to, which tells an applied dominant and an
/// augmented sixth from what they look like.
pub(crate) fn numeral(chord: Chord, key: Key, next: Option<Chord>) -> String {
    use ChordQuality as Q;
    let place = chord.root.0 - key.tonic.0;
    let next_place = next.map(|next| next.root.0 - key.tonic.0);
    let diatonic = chord.tones().all(|tone| key.has(tone));
    let quality = chord.quality;

    // The augmented sixth on the lowered sixth step sounds like a dominant
    // seventh and goes to the dominant.
    let to_dominant = next.is_some_and(|next| {
        next.root.pitch_class() == (key.tonic.pitch_class() + 7) % 12
            || (next.root.pitch_class() == key.tonic.pitch_class() && next.inversion() == Some(2))
    });
    let lowered_sixth =
        chord.root.pitch_class() == (key.tonic.pitch_class() + 8) % 12 && place <= -4;
    let french = (key.tonic.pitch_class() + 2) % 12;
    if quality == Q::Dominant7Flat5
        && to_dominant
        && (lowered_sixth || chord.root.pitch_class() == french)
    {
        return "Fr+6".to_owned();
    }
    if lowered_sixth && to_dominant && quality.is_dominant_seventh() {
        return "Ger+6".to_owned();
    }
    if place == -5 && matches!(quality, Q::Major | Q::Major7) {
        return format!("N{}", figures(chord));
    }

    // Dominants of a step other than the first.
    let dominant = quality.is_dominant_seventh() || quality == Q::Major;
    let leading = matches!(quality, Q::Diminished | Q::Diminished7 | Q::HalfDiminished7);
    let target = if dominant {
        Some(place - 1)
    } else if leading {
        Some(place - 5)
    } else {
        None
    };
    if let Some(target) = target.filter(|target| *target != 0)
        && let Some(step) = applied_step(key, target)
    {
        let resolves = next_place == Some(target);
        // `VII` in minor is a chord of the key until it acts as a dominant.
        let applied = !diatonic
            || (resolves && quality.is_dominant_seventh())
            || (resolves && quality == Q::Diminished7);
        // A borrowed chord (bVI, or in minor I and IV) reads as itself unless it
        // resolves.
        let borrowed = quality == Q::Major && place <= 0 && !resolves;
        if applied && !borrowed {
            let of = if dominant { "V" } else { "vii" };
            return format!("{of}{}{}/{step}", mark(quality), figures(chord));
        }
    }
    format!(
        "{}{}{}",
        step_name(key, place, is_small(quality)),
        mark(quality),
        figures(chord)
    )
}

fn is_small(quality: ChordQuality) -> bool {
    use ChordQuality as Q;
    matches!(
        quality,
        Q::Minor | Q::Minor7 | Q::Diminished | Q::Diminished7 | Q::HalfDiminished7
    )
}

fn mark(quality: ChordQuality) -> &'static str {
    match quality {
        ChordQuality::Diminished | ChordQuality::Diminished7 => "o",
        ChordQuality::HalfDiminished7 => "ø",
        ChordQuality::Augmented => "+",
        ChordQuality::Major7 => "maj",
        _ => "",
    }
}

fn figures(chord: Chord) -> &'static str {
    use ChordQuality as Q;
    let inversion = chord.inversion().unwrap_or(0);
    match chord.quality {
        Q::Suspended4 => "sus4",
        Q::Dominant7Flat5 => ["7b5", "65b5", "43b5", "42b5", "7b5"][inversion],
        Q::Dominant9 | Q::DominantFlat9 if inversion == 0 || inversion == 4 => {
            if chord.quality == Q::Dominant9 {
                "9"
            } else {
                "7b9"
            }
        }
        quality if quality.has_seventh() => ["7", "65", "43", "42", "7"][inversion],
        _ => ["", "6", "64"].get(inversion).copied().unwrap_or(""),
    }
}

/// The numeral of a step `place` fifths above the tonic, with `b` or `#`
/// where it is not in the scale.
fn step_name(key: Key, place: i32, small: bool) -> String {
    let step = (place * 4).rem_euclid(7) as usize;
    let mut alter = (place + 1).div_euclid(7);
    // In minor the third, sixth and seventh steps are the lowered ones; the
    // raised seventh is where its diminished chord always stands.
    if key.mode == Mode::Minor && matches!(step, 2 | 5 | 6) {
        alter += 1;
        if step == 6 && alter == 1 && small {
            alter = 0;
        }
    }
    let name = ["I", "II", "III", "IV", "V", "VI", "VII"][step];
    let sign = if alter < 0 { "b" } else { "#" };
    let sign = sign.repeat(alter.unsigned_abs().min(2) as usize);
    if small {
        format!("{sign}{}", name.to_lowercase())
    } else {
        format!("{sign}{name}")
    }
}

/// The name of the diatonic step a dominant can be applied to: one that has a
/// major or minor chord in the key.
fn applied_step(key: Key, place: i32) -> Option<String> {
    let small = match (key.mode, place) {
        (Mode::Major, -1 | 1) => false,
        (Mode::Major, 2..=4) => true,
        (Mode::Minor, -1) => true,
        (Mode::Minor, 1 | -2 | -3 | -4) => false,
        _ => return None,
    };
    Some(step_name(key, place, small))
}

/// Whether two tones are the same key on a keyboard.
pub(crate) fn same_sound(a: Tone, b: Tone) -> bool {
    a.pitch_class() == b.pitch_class()
}
