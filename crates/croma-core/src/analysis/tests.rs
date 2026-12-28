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
    analyze_harmony(&score(abc), &HarmonyOptions::default()).to_text(0, u32::MAX)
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
    assert!(text.starts_with("keys: 0-5 G; 6-8 D\n"), "{text}");
    assert!(text.contains("7: D/A I64, b2 A7 V7, b3 D I\n"), "{text}");
    assert!(
        text.contains("cadences: 4 HC G; 6 IAC D; 7 PAC D\n"),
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
    let some = analyze_harmony(&score, &HarmonyOptions::default()).to_text(2, 3);
    assert_eq!(
        some,
        "keys: 2-3 G\n2: Em vi\n3: C IV, b2 G I, b3 D7/F# V65, b4 G I\n"
    );
}

#[test]
fn a_pickup_is_bar_zero() {
    let tune = "X:1\nM:4/4\nL:1/4\nK:C\nV:1\nV:2\n\
                [V:1] G | c4 | d4 | [K:G] c4 | d4 |]\n[V:2] z | z4 | G4 | [K:G] z4 | G4 |]\n";
    let text = outline(&score(tune)).to_string();
    assert!(
        text.contains("bars: 5, 0 to 4 (bar 0 is a pickup)"),
        "{text}"
    );
    assert!(text.contains("silent in 0-1, 3"), "{text}");
    assert!(text.contains("at bar: 3 K:G"), "{text}");
    let harmony = analyze_harmony(&score(tune), &HarmonyOptions::default());
    assert_eq!((harmony.bars, harmony.last_bar()), (5, 4));
    assert_eq!(harmony.to_text(0, 0).matches("\n0: ").count(), 1);
    assert!(has_pickup(&score(tune)));
    assert!(!has_pickup(&score("X:1\nM:4/4\nL:1/4\nK:C\nCD\n")));
    // Bar 9 is past the end.
    assert!(!harmony.to_text(0, 9).contains("5:"));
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

#[test]
fn words_over_the_music_are_no_chords() {
    for word in ["Dolce", "Forte", "Coda", "Amen", "Fine", "D.C.", "rit."] {
        assert_eq!(Chord::parse(word), None, "{word}");
    }
    for (symbol, name) in [
        ("A Minor", "Am"),
        ("CMin7", "Cm7"),
        ("CM7", "Cmaj7"),
        ("Cmaj7#11", "Cmaj7"),
        ("Am7b5/Eb", "Am7b5/Eb"),
        ("C6/9", "C"),
        ("Gsus4", "Gsus4"),
        ("G7sus4", "Gsus4"),
        ("F#o7", "F#dim7"),
        ("Bb+", "Bbaug"),
        ("Cadd9", "C"),
    ] {
        let chord = Chord::parse(symbol).map(|chord| chord.to_string());
        assert_eq!(chord.as_deref(), Some(name), "{symbol}");
    }
}

#[test]
fn other_text_leaves_the_chords_heard() {
    let head = "X:1\nM:4/4\nL:1/4\nK:C\n";
    for middle in ["\"rit.\"", "\"rit.\"\"G7\"", "\"G7\"\"rit.\""] {
        let abc = format!("{head}\"C\" [CEG]4 | {middle} [GBdf]4 | [CEGc]4 |]\n");
        let found = text(&abc);
        assert!(found.contains(": G7 V7"), "{found}");
    }
}

#[test]
fn chords_in_minor_and_sixths_have_their_names() {
    let head = "X:1\nM:4/4\nL:1/2\nK:Am\n";
    let sixth = text(&format!(
        "{head}[A,,EAc] [D,DAF] | [F,,AB^d] [E,,B,E^G] | [A,,CEA]2 |]\n"
    ));
    assert!(sixth.contains("2: F7b5 Fr+6"), "{sixth}");
    let picardy = text(&format!(
        "{head}[A,,CEA]2 | [D,DFA]2 | [E,,B,E^G]2 | [A,,^CEA]2 |]\n"
    ));
    assert!(picardy.contains("4: A I\n"), "{picardy}");
}

#[test]
fn the_lowest_note_of_a_chord_is_its_bass() {
    let found = text(
        "X:1\nM:4/4\nL:1/4\nK:C\n[C,E,G,]2 [E,G,]2 | [G,,B,,D,F,]2 [B,,D,F,]2 | [C,E,G,C]4 |]\n",
    );
    assert!(found.contains("2: G7 V7"), "{found}");
    assert!(found.contains("3 PAC C"), "{found}");
}

#[test]
fn drums_and_voices_not_asked_for_stay_out() {
    let drums = text(
        "X:1\nM:4/4\nL:1/4\nK:C\nV:Piano\n[CEG]4 | [B,DFG]4 | [CEGc]4 |]\nV:Drums\n%%cr in id=\"P2-I1\" name=\"Snare\" channel=10 midi-unpitched=39\n[I:cr ni id=\"P2-I1\"]^F ^F ^F ^F | ^F ^F ^F ^F | ^F ^F ^F ^F |]\n",
    );
    assert!(drums.contains("2: G7/B V65"), "{drums}");
    let options = HarmonyOptions {
        voices: vec!["2".to_owned()],
    };
    let abc = "X:1\nM:4/4\nL:1/4\nK:C\nV:1\nV:2\n[V:1] \"C\" c4 | \"G7\" d4 | \"C\" c4 |]\n[V:2] [FAc]4 | [EGB]4 | [ACE]4 |]\n";
    let second = analyze_harmony(&score(abc), &options).to_text(1, u32::MAX);
    assert!(second.contains("1: F "), "{second}");
}

#[test]
fn keys_and_meters_are_read_as_written() {
    assert!(text("X:1\nM:4/4\nL:1/4\nK:B\n\"Bm7\" [BD^FA]4 |]\n").contains("keys: 1 Bm"));
    let huge = "X:1\nM:(9223372036854775807+1)/4\nL:1/4\nK:C\nC4 |\n";
    assert!(!text(huge).is_empty());
    let key = |field: &str| {
        let score = score(&format!("X:1\nK:{field}\nC|\n"));
        let (key, named) = music::signature_key(score.metadata.key.as_ref().expect("key"));
        (key.to_string(), named)
    };
    assert_eq!(key("am"), ("Am".to_owned(), true));
    assert_eq!(key("Am\tclef=bass"), ("Am".to_owned(), true));
    assert_eq!(key("Eb clef=bass"), ("Eb".to_owned(), false));
    assert_eq!(key("D dorian"), ("Dm".to_owned(), true));
}

#[test]
fn chord_notes_last_as_long_as_each_is_written() {
    let score = score("X:1\nM:4/4\nL:1/4\nK:C\n[C1E4G4] z3 |\n");
    let mut lengths: Vec<i64> = (music::music(&score, &[]).sounds.iter())
        .map(|sound| (sound.end - sound.start) * 4 / music::WHOLE)
        .collect();
    lengths.sort_unstable();
    assert_eq!(lengths, [1, 4, 4]);
}

#[test]
fn aligned_symbols_and_implied_chords_are_whole() {
    let aligned =
        score("X:1\nM:4/4\nL:1/4\nK:C\nC E G c | B, D F G |\ns: \"C\" * * * | \"G7\" * * * |\n");
    assert!(outline(&aligned).has_chord_symbols);
    let tune = score("X:1\nM:4/4\nL:1/4\nK:G\nG A B2 | B c d B | G A B2 |]\n");
    let chords = analyze_harmony(&tune, &HarmonyOptions::default()).chords;
    assert_eq!(chords.len(), 1, "{chords:?}");
}
