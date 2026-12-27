use super::*;
use crate::{LowerOptions, ParseOptions, Score, lower_score, parse_document};

/// Bach, Well-Tempered Clavier I, prelude in C: the opening bars.
const PRELUDE: &str = r#"X:1
M:4/4
L:1/16
K:C
=C=E=G=c=e=G=c=e =C=E=G=c=e=G=c=e | =C=D=A=d=f=A=d=f =C=D=A=d=f=A=d=f | =B,=D=G=d=f=G=d=f =B,=D=G=d=f=G=d=f | =C=E=G=c=e=G=c=e =C=E=G=c=e=G=c=e | =C=E=A=e=a=A=e=a =C=E=A=e=a=A=e=a | =C=D^F=A=d^F=A=d =C=D^F=A=d^F=A=d | =B,=D=G=d=g=G=d=g =B,=D=G=d=g=G=d=g | =B,=C=E=G=c=E=G=c =B,=C=E=G=c=E=G=c | =A,=C=E=G=c=E=G=c =A,=C=E=G=c=E=G=c | =D,=A,=D^F=c=D^F=c =D,=A,=D^F=c=D^F=c | =G,=B,=D=G=B=D=G=B =G,=B,=D=G=B=D=G=B |]
"#;

/// A chorale phrase in G that goes to its dominant.
const CHORALE: &str = r#"X:1
M:4/4
L:1/4
K:G
V:S
V:A
V:T clef=bass
V:B clef=bass
[V:S] G | G G A A | B3 B | c B A G | HA3 A | B A G A | ^c d2 e | d ^c d2- | Hd3 |]
[V:A] D | D E E ^D | E3 E | E D C B, | HD3 F | G F E E | E D2 G | F E F2- | HF3 |]
[V:T] B, | B, C C B, | G,3 G, | G, G, D, G, | HF,3 D | D D B, C | A, F,2 B, | A, G, F,2- | HF,3 |]
[V:B] G, | G, C, A,, B,, | E,3 E, | C, G,, F,, G,, | HD,3 D, | G, D, E, C, | A,, D,2 G,, | A,, A,, D,2- | HD,3 |]
"#;

/// Mozart, sonata K. 545: the opening.
const SONATA: &str = r#"X:1
M:4/4
L:1/8
K:C
V:1
V:2 clef=bass
[V:1] c4 e2 g2 | B3 c/d/ c2 z2 | a4 g2 c'2 | g2 f/e/f/g/ e2 z2 |]
[V:2] CGEG CGEG | DGFG CGEG | CAFA CGEG | B,GDG CGEG |]
"#;

const REEL: &str = r#"X:1
T:Speed the Plough
M:4/4
L:1/8
K:G
|:GABc dedB|dedB dedB|c2ec B2dB|c2A2 A2BA|
GABc dedB|dedB dedB|c2ec B2dB|A2F2 G4:|
|:g2gf gdBd|g2f2 e2d2|c2ec B2dB|c2A2 A2df|
g2gf g2Bd|g2f2 e2d2|c2ec B2dB|A2F2 G4:|
"#;

fn score(abc: &str) -> Score {
    let document = parse_document(abc, ParseOptions::default()).value;
    lower_score(&document, LowerOptions)
        .value
        .expect("the test tune lowers")
}

fn text(abc: &str) -> String {
    analyze_harmony(&score(abc), &HarmonyOptions::default()).to_text(1, u32::MAX)
}

fn numerals(abc: &str) -> String {
    let harmony = analyze_harmony(&score(abc), &HarmonyOptions::default());
    let numerals: Vec<String> = harmony.chords.into_iter().map(|c| c.numeral).collect();
    numerals.join(" ")
}

#[test]
fn arpeggios_are_read_as_the_chords_they_break() {
    let harmony = analyze_harmony(&score(PRELUDE), &HarmonyOptions::default());
    assert!(!harmony.implied);
    let chords: Vec<String> = harmony.chords.iter().map(|c| c.chord.to_string()).collect();
    assert_eq!(
        chords.join(" "),
        "C Dm7/C G7/B C Am/C D7/C G/B Cmaj7/B Am7 D7 G"
    );
}

#[test]
fn a_chorale_modulates_and_cadences() {
    let text = text(CHORALE);
    assert!(text.starts_with("keys: 1-6 G; 7-9 D\n"), "{text}");
    assert!(text.contains("8: D/A I64, b2 A7 V7, b3 D I\n"), "{text}");
    assert!(
        text.contains("cadences: 5 HC G; 7 IAC D; 8 PAC D\n"),
        "{text}"
    );
}

#[test]
fn an_alberti_bass_keeps_its_harmony() {
    assert_eq!(numerals(SONATA), "I V43 I IV64 I V65 I");
}

#[test]
fn chromatic_chords_have_their_names() {
    let sixth = "X:1\nM:4/4\nL:1/2\nK:Am\n[A,,EAc] [D,DAF] | [F,,CA^D] [E,,B,E^G] | \
                 [E,,CEA] [E,,B,^GD] | [A,,CEA]2 |]\n";
    assert_eq!(numerals(sixth), "i iv Ger+6 V i64 V7 i");
    let neapolitan = "X:1\nM:4/4\nL:1/2\nK:Am\n[A,,CEA]2 | [D,F_Bd]2 | [E,,DE^GB]2 | \
                      [A,,CEA]2 |]\n";
    assert_eq!(numerals(neapolitan), "i N6 V7 i");
}

#[test]
fn a_tune_on_its_own_implies_plain_chords() {
    let harmony = analyze_harmony(&score(REEL), &HarmonyOptions::default());
    assert!(harmony.implied);
    assert_eq!(harmony.keys.len(), 1);
    assert_eq!(harmony.keys[0].key.to_string(), "G");
    assert_eq!(harmony.chords[0].numeral, "I");
    assert!(harmony.chords.iter().all(|c| c.chord.bass == c.chord.root));
}

#[test]
fn written_chord_symbols_are_taken_as_they_stand() {
    let lead = "X:1\nM:4/4\nL:1/8\nK:F\n\"Gm7\"d2 f2 d2 B2 | \"C7\"c2 e2 g2 _b2 | \
                \"F6/A\"f8 | \"^slowly\"\"F\"f8 |]\n";
    let harmony = analyze_harmony(&score(lead), &HarmonyOptions::default());
    assert!(harmony.chords.iter().all(|chord| chord.written));
    assert_eq!(numerals(lead), "ii7 V7 I6 I");
    assert!(outline(&score(lead)).has_chord_symbols);
}

#[test]
fn transposing_voices_sound_at_concert_pitch_and_drums_have_none() {
    let abc = "X:1\nM:3/4\nL:1/4\nK:Bb\nV:1 transpose=-2\nV:2 clef=bass\nV:3 clef=perc\n\
               [V:1] [K:C] c e g | b, d f | c3 |]\n\
               [V:2] [K:Bb] [B,DF]3 | [CEFA]3 | [B,DF]3 |]\n\
               [V:3] C ^F C | C ^F C | C3 |]\n";
    assert_eq!(numerals(abc), "I V43 I");
}

#[test]
fn one_voice_and_some_bars_can_be_asked_for() {
    let score = score(CHORALE);
    let options = HarmonyOptions::default().voices(vec!["S".to_owned()]);
    assert!(analyze_harmony(&score, &options).implied);
    let some = analyze_harmony(&score, &HarmonyOptions::default()).to_text(3, 4);
    assert_eq!(
        some,
        "keys: 3-4 G\n3: Em vi\n4: C IV, b2 G I, b3 D7/F# V65, b4 G I\n"
    );
}

#[test]
fn the_outline_counts_and_finds_what_returns() {
    let text = outline(&score(REEL)).to_string();
    assert_eq!(
        text,
        "bars: 16 | M:4/4 | K:G\nvoice 1: F#4 to G5, 93 notes\n\
         at bar: 1 |:; 8 :|; 9 |:; 16 :|\nsame bars: 5-7 = 1-3; 14-15 = 10-11\n"
    );
}

#[test]
fn the_outline_shows_changes_and_silence() {
    let abc = "X:1\nM:4/4\nL:1/4\nQ:1/4=90\nK:C\nV:1\nV:2\n\
               [V:1] CDEF | [M:3/4] GAB | [K:G] GAB |]\nw: a b c d e\n\
               [V:2] z4 | z3 | G,3 |]\n";
    let text = outline(&score(abc)).to_string();
    assert!(text.contains("at bar: 2 M:3/4; 3 K:G\n"), "{text}");
    assert!(
        text.contains("voice 2: G3 to G3, 1 notes, silent in 1-2\n"),
        "{text}"
    );
    assert!(text.contains("lyrics"), "{text}");
    assert!(!text.contains("same bars"), "{text}");
}

#[test]
fn nothing_to_analyze_is_no_error() {
    for abc in [
        "X:1\nK:C\n",
        "X:1\nK:C\nz4|z4|\n",
        "X:1\nM:none\nK:none\nC\n",
        "X:1\nK:C\n[CEG]0|\n",
        "X:1\nK:C\nV:1\nV:2\n[V:1]C|\n",
    ] {
        let document = parse_document(abc, ParseOptions::default()).value;
        if let Some(score) = lower_score(&document, LowerOptions).value {
            let _ = outline(&score).to_string();
            let _ = analyze_harmony(&score, &HarmonyOptions::default()).to_text(1, 9);
        }
    }
}

#[test]
fn bar_ranges_join_neighbours() {
    assert_eq!(bar_ranges([1, 2, 3, 5, 7, 8]), "1-3, 5, 7-8");
    assert_eq!(bar_ranges([]), "");
}
