//! Facts about a [`Score`](crate::Score) that take counting or harmonic
//! analysis to find, for programs and language models that should not have to
//! read (and count) the whole ABC text to learn them.
//!
//! - [`outline`]: bars, voices with their ranges and silent bars, meter, key
//!   and tempo changes, section labels, repeats, and passages that come back.
//! - [`analyze_harmony`]: keys, chords with Roman numerals, and cadences, bar
//!   by bar. What can be heard more than one way is marked
//!   [`uncertain`](ChordSpan::uncertain), with the runner-up.
//!
//! Everything here is deterministic and works on sounding pitch: transposing
//! voices are read at concert pitch and percussion is left out. Bars have the
//! numbers a printed page gives them: from 1 in the order they are written,
//! and a pickup before them is bar 0.
//!
//! ```
//! use croma_core::analysis::{HarmonyOptions, analyze_harmony};
//! use croma_core::{LowerOptions, ParseOptions, lower_score, parse_document};
//!
//! let abc = "X:1\nM:4/4\nL:1/4\nK:C\n[CEG]4 | [B,DFG]4 | [CEGc]4 |]\n";
//! let document = parse_document(abc, ParseOptions::default()).value;
//! let score = lower_score(&document, LowerOptions).value.expect("a tune");
//! let harmony = analyze_harmony(&score, &HarmonyOptions::default());
//! let numerals: Vec<_> = harmony.chords.iter().map(|c| c.numeral.as_str()).collect();
//! assert_eq!(numerals, ["I", "V65", "I"]);
//! ```

mod cadence;
mod chord;
mod harmony;
mod key;
mod music;
mod outline;
mod roman;
mod segment;

pub use cadence::{Cadence, CadenceKind};
pub use chord::{Chord, ChordQuality, Tone};
pub use harmony::{ChordSpan, HarmonyAnalysis, HarmonyOptions, KeySpan, analyze_harmony};
pub use key::{Key, Mode};
pub use music::has_pickup;
pub use outline::{BarChange, Passage, ScoreOutline, VoiceOutline, outline};

/// `3-5, 8`: bar numbers as ranges.
pub fn bar_ranges(bars: impl IntoIterator<Item = u32>) -> String {
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for bar in bars {
        match ranges.last_mut() {
            Some((_, last)) if *last == bar => {}
            Some((_, last)) if last.checked_add(1) == Some(bar) => *last = bar,
            _ => ranges.push((bar, bar)),
        }
    }
    let ranges: Vec<String> = ranges
        .into_iter()
        .map(|(first, last)| {
            if first == last {
                first.to_string()
            } else {
                format!("{first}-{last}")
            }
        })
        .collect();
    ranges.join(", ")
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
