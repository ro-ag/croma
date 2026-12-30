//! End-to-end regressions: small inputs that once came out wrong, each checked on
//! the MusicXML or ABC croma writes for it. XML is compared without white space
//! between elements.

use crate::{
    AbcWriteOptions, ExportOptions, LowerOptions, ParseOptions, export_musicxml,
    export_musicxml_with_options, lower_score, parse_document, write_abc,
};

fn compact(xml: &str) -> String {
    xml.lines().map(str::trim).collect()
}

fn xml_and_codes(abc: &str) -> (String, Vec<&'static str>) {
    let export = export_musicxml(abc).unwrap_or_else(|error| panic!("{abc}\n{error:?}"));
    let codes = export.diagnostics.iter().map(|d| d.code).collect();
    (compact(&export.musicxml), codes)
}

/// The exported XML of ABC that must not cause any diagnostic.
fn clean_xml(abc: &str) -> String {
    let (xml, codes) = xml_and_codes(abc);
    assert!(codes.is_empty(), "{abc}\n{codes:?}");
    xml
}

fn engraved(abc: &str) -> String {
    let options = ExportOptions::default().engrave();
    compact(
        &export_musicxml_with_options(abc, options)
            .expect("exports")
            .musicxml,
    )
}

fn measure(xml: &str, number: u32) -> &str {
    let start = xml
        .find(&format!("<measure number=\"{number}\""))
        .unwrap_or_else(|| panic!("no measure {number} in {xml}"));
    let rest = &xml[start..];
    &rest[..rest.find("</measure>").expect("measure end")]
}

/// The notes as `step alter octave`, `r` for a rest, with `+` for chord members.
fn notes(xml: &str) -> String {
    let text = |note: &str, tag: &str| {
        let (_, rest) = note.split_once(&format!("<{tag}>"))?;
        rest.split('<').next().map(str::to_owned)
    };
    let mut out = Vec::new();
    for note in xml.split("<note").skip(1).filter(|n| !n.starts_with('s')) {
        let note = note.split("</note>").next().unwrap_or(note);
        let chord = if note.contains("<chord/>") { "+" } else { "" };
        let grace = if note.contains("<grace") { "~" } else { "" };
        out.push(match text(note, "step") {
            Some(step) => format!(
                "{chord}{grace}{step}{}{}",
                match text(note, "alter").as_deref() {
                    Some("1") => "#",
                    Some("-1") => "b",
                    _ => "",
                },
                text(note, "octave").unwrap_or_default()
            ),
            None => "r".to_owned(),
        });
    }
    out.join(" ")
}

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[track_caller]
fn assert_has(xml: &str, needles: &[&str]) {
    for needle in needles {
        assert!(xml.contains(needle), "missing {needle}\nin {xml}");
    }
}

fn rewrite(abc: &str) -> String {
    let document = parse_document(abc, ParseOptions::default());
    let score = lower_score(&document.value, LowerOptions).value;
    write_abc(&score.expect("score"), AbcWriteOptions::default())
}

/// `abc` is what croma itself writes, so writing it again changes nothing.
#[track_caller]
fn assert_stable(abc: &str) {
    assert_eq!(rewrite(abc), abc);
}

// ---- Reading ABC -----------------------------------------------------------

#[test]
fn every_continuation_line_is_read() {
    let xml = clean_xml("X:1\nK:C\nCDEF|\nw: one\n+: two\n+: three\n+: four\n");
    assert_has(
        &xml,
        &["<text>one<", "<text>two<", "<text>three<", "<text>four<"],
    );
    let xml = clean_xml("X:1\nK:C\nV:1 % comment\n+: C D E F |\n");
    assert_eq!(notes(&xml), "C4 D4 E4 F4");
}

#[test]
fn body_voice_lines_take_clefs_with_a_suffix() {
    let xml = clean_xml("X:1\nK:C\nV:1 bass-8\nC, D, |\n");
    assert_has(
        &xml,
        &["<sign>F</sign><line>4</line><clef-octave-change>-1</clef-octave-change>"],
    );
    assert_eq!(notes(&xml), "C2 D2");
}

#[test]
fn dialect_instructions_apply_from_their_own_line() {
    let xml = clean_xml("X:1\nI:linebreak !\nK:C\nCDEF|!GABc|\n");
    assert_eq!(notes(measure(&xml, 2)), "G4 A4 B4 C5");
    let xml = clean_xml("X:1\nK:C\n!f!C |\nI:decoration +\n+p+G |\n");
    assert_has(measure(&xml, 1), &["<f/>"]);
    assert_has(measure(&xml, 2), &["<p/>"]);
}

#[test]
fn key_none_takes_modifiers() {
    let xml = clean_xml("X:1\nK:D clef=bass\nF, | [K:none octave=-1] F |\n");
    assert_has(measure(&xml, 2), &["<fifths>0</fifths>"]);
    assert_eq!(notes(&xml), "F#3 F3");
}

#[test]
fn quoted_ending_before_a_chord() {
    let xml = clean_xml("X:1\nK:C\nC D | [\"1st time\" [CEG]2 G2 :|\n");
    assert_has(measure(&xml, 2), &["type=\"start\">1st time</ending>"]);
    assert_eq!(notes(measure(&xml, 2)), "C4 +E4 +G4 G4");
}

#[test]
fn malformed_values_are_reported() {
    for (abc, code) in [
        ("X:1\nM:4/0\nK:C\nC|\n", "abc.field.invalid_m"),
        ("X:1\nL:1/0\nK:C\nC|\n", "abc.field.invalid_l"),
        ("X:1\nK:C\nC [ ] D|\n", "abc.music.empty_chord"),
        ("X:1\nK:C\nC//2 D|\n", "abc.music.malformed_length"),
    ] {
        assert_eq!(xml_and_codes(abc).1, [code], "{abc}");
    }
    assert_eq!(xml_and_codes("X:1\nK:C\n|:C|1 D:[2 E|\n").1.len(), 1);
}

#[test]
fn score_directive_ends_ids_at_comments_and_marks() {
    for directive in ["(1 2) % both", "(1* 2)", "(1, 2)"] {
        let xml = clean_xml(&format!(
            "X:1\n%%score {directive}\nK:C\nV:1\nC|\nV:2\nG|\n"
        ));
        assert_eq!(count(&xml, "<part id="), 1, "{directive}");
        assert_eq!(notes(&xml), "C4 G4", "{directive}");
    }
}

#[test]
fn repeated_voice_definitions_add_up() {
    let xml = clean_xml("X:1\nV:1 clef=bass\nV:1 name=\"Cello\"\nK:C\nC,|\n");
    assert_has(&xml, &["<part-name>Cello<", "<sign>F</sign><line>4</line>"]);
}

#[test]
fn slurs_and_dotted_ties_inside_brackets() {
    let (xml, codes) = xml_and_codes("X:1\nL:1/4\nK:C\n{[C(]}D E F G |\n");
    assert_eq!(codes, ["abc.music.unclosed_slur"]);
    assert_eq!(notes(&xml), "~C4 D4 E4 F4 G4");
    let xml = clean_xml("X:1\nK:C\n[C.-E] [CE]|\n");
    assert_eq!(count(&xml, "line-type=\"dotted\""), 2);
}

#[test]
fn standard_header_fields_are_known() {
    clean_xml("X:1\nT:T\nS:Trad\nB:Book\nD:Disc\nF:url\nG:Group\nH:History\nN:Note\nK:C\nC|\n");
}

#[test]
fn unfinished_entities_are_decoded_once() {
    // Quadratic decoding needed minutes for this.
    let text = "&".repeat(200_000);
    let export = export_musicxml(&format!("X:1\nT:{text}\nK:C\nC|\nw: {text}\n"));
    assert!(export.is_ok());
}

// ---- Building the score ----------------------------------------------------

#[test]
fn additive_meter_without_parentheses() {
    let xml = clean_xml("X:1\nM:2+3/8\nL:1/8\nK:C\nZ | C D E F G |\n");
    assert_has(
        &xml,
        &[
            "<beats>2+3</beats><beat-type>8</beat-type>",
            "<rest measure=\"yes\"/>",
        ],
    );
}

#[test]
fn an_overlay_does_not_take_over_a_tie() {
    let xml = clean_xml("X:1\nM:4/4\nL:1/4\nK:C\nC D E F- & F A B c | F4 |\n");
    assert_eq!(count(measure(&xml, 1), "<tie type=\"start\"/>"), 1);
    assert_has(measure(&xml, 2), &["<tie type=\"stop\"/>"]);
}

#[test]
fn overlays_follow_the_meter_and_start_at_the_measure() {
    clean_xml("X:1\nM:4/4\nL:1/4\nK:C\nC D E F | [M:3/4] & C D E |\n");
    let xml = clean_xml("X:1\nM:4/4\nL:1/4\nK:C\nC D E F & [Q:1/4=120] G A B c |\n");
    assert!(xml.find("<per-minute>120") < xml.find("<step>D"));
}

#[test]
fn a_spacer_takes_no_tuplet_slot() {
    let xml = clean_xml("X:1\nM:4/4\nL:1/8\nK:C\n(3 \"G\"y C D E F2 |\n");
    assert_eq!(count(&xml, "<time-modification>"), 3);
    let last = xml.rfind("<tuplet type=\"stop\"").expect("stop");
    assert!(xml.find("<step>E") < Some(last) && Some(last) < xml.find("<step>F"));
}

#[test]
fn ties_join_equal_pitches_only() {
    for abc in ["X:1\nK:C\n^C- =C|\n", "X:1\nK:C\n^F- [K:G] [=F F]2|\n"] {
        let (xml, codes) = xml_and_codes(abc);
        assert_eq!(codes, ["abc.music.unmatched_tie"], "{abc}");
        assert_eq!(count(&xml, "<tie "), 0, "{abc}");
    }
    let xml = xml_and_codes("X:1\nK:C\n^F- [K:G] [=F F]2|\n").0;
    assert_eq!(notes(&xml), "F#4 F4 +F4");
}

#[test]
fn a_bare_tempo_uses_the_current_unit_length() {
    let xml = clean_xml("X:1\nM:4/4\nL:1/8\nK:C\nL:1/4\nQ:120\nC D E F |\n");
    assert_has(
        &xml,
        &[
            "<beat-unit>quarter</beat-unit><per-minute>120<",
            "tempo=\"120.00\"",
        ],
    );
}

#[test]
fn pipe_keys_and_keys_that_add_to_none() {
    let xml = clean_xml("X:1\nK:Hp\nF G c |\n");
    assert_has(&xml, &["<fifths>2</fifths>"]);
    assert_eq!(notes(&xml), "F#4 G4 C#5");
    let xml = clean_xml("X:1\nK:none\nF | [K:^F] F G |\n");
    assert_eq!(notes(&xml), "F4 F#4 G4");
}

#[test]
fn inline_midi_belongs_to_the_inline_voice() {
    let abc = "X:1\nK:C\n[V:1] [I:MIDI program 0] C|\n[V:2] [I:MIDI program 40] G|\n";
    let (xml, _) = xml_and_codes(abc);
    let second = xml.find("<score-part id=\"P2\"").expect("P2");
    assert_has(&xml[..second], &["<midi-program>1<"]);
    assert_has(&xml[second..], &["<midi-program>41<"]);
}

#[test]
fn an_unused_default_voice_does_not_count() {
    let music = "\nC D E F | |: G A B c :|\n";
    let named = clean_xml(&format!("X:1\nM:4/4\nL:1/4\nK:C\nV:Melody{music}"));
    assert_eq!(count(&named, "<measure "), 2);
}

#[test]
fn a_tuplet_out_of_range_is_reported_once() {
    let (_, codes) = xml_and_codes("X:1\nK:C\n(10 C D|\n");
    assert_eq!(codes, ["abc.music.invalid_tuplet"]);
}

#[test]
fn large_tempo_beats_add_up() {
    let xml = clean_xml("X:1\nL:1/4\nQ:3221225471/3221225472 3221225473/3221225472=120\nK:C\nC|\n");
    assert_has(&xml, &["tempo=\"960.00\""]);
}

#[test]
fn grace_notes_share_the_octave_shift() {
    let xml = clean_xml("X:1\nK:C octave=-1\n{g}a b |\n");
    assert_eq!(notes(&xml), "~G4 A4 B4");
}

#[test]
fn verses_after_a_continued_one_and_after_too_many_syllables() {
    let xml = clean_xml("X:1\nK:C\nC D E F |\nw: one two\n+: three four\nw: a b c d\n");
    assert_eq!(count(&xml, "<lyric number=\"1\">"), 4);
    assert_eq!(count(&xml, "<lyric number=\"2\">"), 4);
    let (xml, _) = xml_and_codes("X:1\nK:C\nC D |\nw: one two three-four\nE F |\nw: five six\n");
    assert_eq!(count(&xml, "<syllabic>single</syllabic>"), 4);
}

#[test]
fn a_full_measure_rest_follows_the_meter() {
    let xml = clean_xml("X:1\nM:4/4\nL:1/4\nK:C\nC D E F |\nM:3/4\nZ |\n");
    assert_has(measure(&xml, 2), &["<rest measure=\"yes\"/>"]);
}

#[test]
fn slurs_can_end_on_a_rest() {
    let xml = clean_xml("X:1\nL:1/4\nK:C\nC (z z) D |\n");
    let stop = xml.find("<slur type=\"stop\"").expect("stop");
    assert!(xml.find("<slur type=\"start\"") < Some(stop));
    assert!(Some(stop) < xml.find("<step>D"));
}

#[test]
fn a_chord_takes_its_note_instrument() {
    let abc = "X:1\nL:1/4\n%%cr in id=\"P1-I1\" name=\"Snare\"\n%%cr in id=\"P1-I2\" name=\"Kick\"\n\
               K:C\n[I:cr ni id=\"P1-I2\"][CEG] D|\n";
    let (xml, _) = xml_and_codes(abc);
    let used = xml.find("<instrument id=\"P1-I2\"/>").expect("instrument");
    assert!(Some(used) < xml.find("<step>E"));
    assert_eq!(count(&xml, "<instrument id="), 1);
}

#[test]
fn tempo_words_in_the_body() {
    let xml = clean_xml("X:1\nK:C\nC |\nQ:Allegro\nG |\n");
    assert_has(measure(&xml, 2), &["<words>Allegro</words>"]);
}

#[test]
fn a_clef_from_the_first_body_voice_line_is_the_initial_one() {
    let xml = clean_xml("X:1\nK:C\nV:1 clef=bass\nC,|\n");
    assert_eq!(count(&xml, "<clef>"), 1);
    assert_has(&xml, &["<sign>F</sign>"]);
}

#[test]
fn middle_marks_cancel() {
    let one = clean_xml("X:1\nV:1 middle=c,'\nK:C\nC|\n");
    let other = clean_xml("X:1\nV:1 middle=c\nK:C\nC|\n");
    assert_eq!(notes(&one), notes(&other));
    let long = format!("X:1\nV:1 middle=c{}\nK:C\nC|\n", "'".repeat(300));
    assert!(export_musicxml(&long).is_ok());
}

// ---- Writing ABC -----------------------------------------------------------

#[test]
fn written_abc_reads_back_the_same() {
    for body in [
        "L:1/8\nK:C\nC4 | [K:clef=bass] C,4 |\n",
        "L:1/8\nK:C\nC4 | [K:G octave=1] C4 | [K:C octave=0] C4 |\n",
        "L:1/8\nK:C\nV:1 name=\"50\\% off\" clef=bass\nC, D, |\n",
        "T:Line 1&#10;Line 2\nL:1/8\nK:C\n\"^Above&#10;Next\"C |\n",
        "L:1/8\nK:C\n.(C D) C.- C |\n",
        "T:Test\nL:1/8\nQ:Allegro\nK:C\nC D |\n",
        "L:1/8\nK:C\nC4 | [\"1st &quot;time&quot;\" D4 |\n",
        "%%score (1 2)\nL:1/8\nK:C\nV:1\n(C [I:cr xs pair=1 role=start]D E) F |\n\
         V:2\nG [I:cr xs pair=1 role=stop]A B c |\n",
    ] {
        assert_stable(&format!("X:1\n{body}"));
    }
}

#[test]
fn extreme_lengths_and_octaves_are_written() {
    assert!(rewrite("X:1\nL:1/2\nK:C\nC1073741823 |\n").contains("\nC4294967292 |"));
    let high = format!("X:1\nK:C clef=treble+8\nC & c{} |\n", "'".repeat(125));
    rewrite(&high);
}

// ---- Writing MusicXML ------------------------------------------------------

#[test]
fn grace_chords_are_separate_and_ordered() {
    let xml = clean_xml("X:1\nK:C\n{[CE]}D|\n");
    assert_has(&xml, &["<note><grace/><chord/><pitch>"]);
    assert_eq!(
        notes(&clean_xml("X:1\nK:C\n{C[EG]}D|\n")),
        "~C4 ~E4 +~G4 D4"
    );
}

#[test]
fn non_traditional_keys_have_no_fifths() {
    let xml = clean_xml("X:1\nK:C ^f\nF|\n");
    assert_has(&xml, &["<key><key-step>F</key-step>"]);
    assert!(!xml.contains("<fifths>"));
}

#[test]
fn characters_xml_cannot_hold_are_left_out() {
    let xml = export_musicxml("X:1\nT:A\u{1}B\u{ffff}\nK:C\nC|\n").expect("exports");
    assert!(!xml.musicxml.contains(['\u{1}', '\u{ffff}']));
}

#[test]
fn voices_on_one_staff_share_barlines_and_endings() {
    let xml = clean_xml("X:1\n%%score (1 2)\nK:C\nV:1\nC :|\nV:2\nG :|\n");
    assert_eq!(count(&xml, "<barline"), 1);
    let (xml, _) = xml_and_codes("X:1\n%%score (1 2)\nK:C\nV:1\n|: C |1 G :|\nV:2\n|: E |2 C :|\n");
    for barline in xml.split("<barline").skip(1) {
        let barline = barline.split("</barline>").next().unwrap_or_default();
        assert!(count(barline, "<ending") <= 1, "{barline}");
    }
}

#[test]
fn slur_and_tie_numbers_are_reused() {
    let xml = clean_xml(&format!("X:1\nK:C\n{}|\n", "(CD)".repeat(20)));
    assert_eq!(count(&xml, "<slur type=\"start\" number=\"1\"/>"), 20);
    let xml = clean_xml(&format!("X:1\nK:C\n{}|\n", "C-C ".repeat(20)));
    assert_eq!(count(&xml, "<tied type=\"start\" number=\"1\"/>"), 20);
}

#[test]
fn tempos_without_a_plain_beat_or_a_text() {
    let xml = clean_xml("X:1\nL:1/4\nQ:1/4=120\nK:C\nC | [Q:1/4 3/8=40] G |\n");
    assert_has(measure(&xml, 2), &["<words>", "tempo=\"100.00\""]);
    let xml = clean_xml("X:1\nK:C\n[I:cr st bpm=120]C|\n");
    assert_has(&xml, &["</attributes><sound tempo=\"120.00\"/><note>"]);
}

#[test]
fn overlay_chords_keep_the_tuplet_on_every_member() {
    let (xml, _) = xml_and_codes("X:1\nM:6/8\nL:1/8\nK:C\nCCC DDD & (4[CE][DF][EG][FA]|\n");
    assert_eq!(count(&xml, "<actual-notes>4</actual-notes>"), 8);
}

#[test]
fn accidentals_before_an_overlay_end_at_the_bar() {
    let xml = clean_xml("X:1\nL:1/4\nM:3/4\nK:G\nd2 ^c & z2 A | ddc |\n");
    assert!(notes(measure(&xml, 1)).contains("C#5"));
    assert_eq!(notes(measure(&xml, 2)), "D5 D5 C5");
}

#[test]
fn slurs_that_never_close_leave_numbers_for_the_others() {
    let xml = xml_and_codes(&format!(
        "X:1\nL:1/4\nM:4/4\nK:C\n{}(CD) EF |\n",
        "(C (D (E (F | ".repeat(5)
    ))
    .0;
    let bar = measure(&xml, 6);
    let number = |kind: &str| {
        let (_, rest) = bar
            .split_once(&format!("<slur type=\"{kind}\" number=\""))
            .expect(kind);
        rest.split('"').next().map(str::to_owned)
    };
    assert_eq!(number("start"), number("stop"));
}

#[test]
fn ending_ranges_are_written_as_lists() {
    let xml = clean_xml("X:1\nK:C\n|: C |1-3 G :|4 c ||\n");
    assert_has(
        &xml,
        &["<ending number=\"1,2,3\" type=\"start\">1-3</ending>"],
    );
    assert_has(&xml, &["<ending number=\"1,2,3\" type=\"stop\"/>"]);
}

#[test]
fn directions_on_inner_chord_notes_are_written() {
    assert_has(
        &clean_xml("X:1\nK:C\n[C !f!E] D|\n"),
        &["<dynamics><f/></dynamics>"],
    );
}

#[test]
fn a_length_without_a_note_type_is_reported() {
    let (_, codes) = xml_and_codes("X:1\nL:1/8\nK:C\n(5:4 C5 D E F G |\n");
    assert_eq!(codes, ["abc.musicxml.duration.unsupported_note_type"]);
}

#[test]
fn engraving_follows_meter_clef_and_written_length() {
    let xml = engraved("X:1\nM:4/4\nL:1/8\nK:C\nCDEF GABC | [M:6/8] CDE FGA |\n");
    assert_eq!(
        count(measure(&xml, 2), "<beam number=\"1\">begin</beam>"),
        2
    );
    let xml = engraved("X:1\nL:1/4\nK:C\nC | [K:clef=bass] F, G, | A, B, |\n");
    assert_eq!(count(&xml, "<stem>down</stem>"), 4);
    let xml = engraved("X:1\nM:4/4\nL:1/8\nK:C\n(3:2:4 C/ D E/ F z2|\n");
    assert_has(&xml, &["<beam number=\"2\">backward hook</beam>"]);
    let xml = engraved("X:1\nL:1/4\nK:C\n(C c) z2|\n");
    assert_has(&xml, &["<slur type=\"stop\" number=\"1\"/>"]);
}

#[test]
fn midi_volume_and_pan_stay_in_range() {
    let abc = "X:1\n%%MIDI program 0\n%%MIDI control 7 200\n%%MIDI control 10 250\nK:C\nC|\n";
    let (xml, _) = xml_and_codes(abc);
    for (tag, limit) in [("volume", 100.0), ("pan", 180.0)] {
        for text in xml.split(&format!("<{tag}>")).skip(1) {
            let value: f64 = text
                .split('<')
                .next()
                .unwrap_or_default()
                .parse()
                .expect("a number");
            assert!(value.abs() <= limit, "{tag} {value}");
        }
    }
}

#[test]
fn tuplets_with_display_details_keep_their_number() {
    let xml =
        xml_and_codes("X:1\nL:1/8\nK:C\n(3 C !musicxml-tuplet-detail-v1-byes! (3 D E F G|\n").0;
    assert_has(
        &xml,
        &["<tuplet type=\"start\" number=\"2\" bracket=\"yes\"/>"],
    );
}

#[test]
fn clef_none_is_written() {
    assert_has(
        &clean_xml("X:1\nK:C clef=none\nC|\n"),
        &["<clef><sign>none</sign></clef>"],
    );
}

/// The body of a tune in C with a quarter unit note and 4/4.
fn tune(body: &str) -> String {
    format!("X:1\nM:4/4\nL:1/4\nK:C\n{body}\n")
}

#[test]
fn attachments_of_chord_notes_stay_with_the_chord() {
    // After-grace notes once.
    let xml = clean_xml(&tune("[CE][I:cr ag]{g}|"));
    assert_eq!(notes(&xml), "C4 +E4 ~G5");
    // Directions after the whole grace chord.
    let xml = clean_xml(&tune("{[!f!CE]}D|"));
    assert!(xml.find("<dynamics>") > xml.rfind("<grace"), "{xml}");
    // What follows the last note of a chord belongs to no note.
    let (xml, codes) = xml_and_codes(&tune("[C !f!] D|"));
    assert!(!xml.contains("<dynamics>"), "{xml}");
    assert_eq!(codes, ["abc.music.trailing_chord_attachment"]);
}

#[test]
fn changes_in_an_overlay_come_before_the_notes_at_their_onset() {
    let xml = clean_xml(&tune("C2 E2 & [K:G] F4|"));
    assert_has(&xml, &["<fifths>1</fifths>"]);
    assert!(xml.find("<fifths>1</fifths>") < xml.find("<note>"), "{xml}");
    assert_eq!(notes(&xml), "C4 E4 F#4");
}

#[test]
fn cross_voice_slurs_on_chords_are_written_once() {
    let abc = "X:1\nM:4/4\nL:1/4\n%%score (1 2)\nK:C\nV:1\n[I:cr xs pair=1 role=start][CE] D E F|\n\
               V:2\n[I:cr xs pair=1 role=stop]G A B c|\n";
    let written = rewrite(abc);
    assert_has(&written, &["[I:cr xs pair=1 role=start][CE]2"]);
    assert_eq!(count(&written, "(["), 0, "{written}");
    assert_stable(&written);
}

#[test]
fn continued_score_directives_are_written_on_one_line() {
    let abc = "X:1\nI:score (1 2)\n+: (3 4)\nK:C\nV:1\nC|\nV:2\nD|\nV:3\nE|\nV:4\nF|\n";
    assert_has(&rewrite(abc), &["%%score (1 2) (3 4)\n"]);
}

#[test]
fn malformed_header_meters_and_keys_are_reported() {
    let (_, codes) = xml_and_codes("X:1\nM:bad\nK:???\nC|\n");
    assert_eq!(codes, ["abc.field.invalid_m", "abc.field.invalid_k"]);
}

#[test]
fn midi_between_two_lines_of_a_voice_is_the_voices() {
    let abc = "X:1\nV:1 name=\"Violin\"\nV:2 name=\"Cello\"\n%%MIDI program 42\nV:2 clef=bass\n\
               K:C\nV:1\nC|\nV:2\nC,|\n";
    let (xml, _) = xml_and_codes(abc);
    assert_has(&xml, &["<score-instrument id=\"P2-I1\">"]);
    assert!(!xml.contains("P1-I1"), "{xml}");
}

#[test]
fn a_later_nm_replaces_an_earlier_name() {
    let xml = clean_xml("X:1\nV:1 name=\"Violin\"\nV:1 nm=\"Vln\"\nK:C\nC|\n");
    assert_has(&xml, &["<part-name>Vln</part-name>"]);
}

#[test]
fn unison_ties_carry_their_accidental_once() {
    let (xml, _) = xml_and_codes(&tune("[^F4 ^F4]-|{=F} F4|"));
    assert_eq!(notes(measure(&xml, 2)), "~F4 F4");
}

#[test]
fn a_key_change_adds_to_an_explicit_key() {
    let abc = "X:1\nM:4/4\nL:1/4\nK:exp ^f\nF4|[K:_b] F2 B2|\n";
    assert_eq!(notes(measure(&clean_xml(abc), 2)), "F#4 Bb4");
}

#[test]
fn symbol_lines_mean_what_the_same_marks_mean_in_the_music() {
    let xml = clean_xml(&tune("C D E F|\ns: !f! !fermata! \"^slow\" \"B\\u266d\""));
    assert_has(
        &xml,
        &[
            "<dynamics><f/></dynamics>",
            "<fermata type=\"upright\"/>",
            "<direction placement=\"above\"><direction-type><words>slow</words>",
            "<words>B\u{266d}</words>",
        ],
    );
    let written = rewrite(&tune("C D E F|\ns: \"Caf\\'e\" * * *"));
    assert_eq!(rewrite(&written), written);
    assert_has(&clean_xml(&written), &["<words>Caf\u{e9}</words>"]);
}

#[test]
fn long_carriers_on_their_own_line_are_reported() {
    let abc = "X:1\nI:croma-time-symbol symbol=cut\nM:2/2\nL:1/4\nK:C\n\
               %%croma-musicxml-instrument id=\"P1-I1\" name=\"Drum\" channel=10\nC D E F|\n";
    let (xml, codes) = xml_and_codes(abc);
    assert_eq!(codes, ["abc.lower.deprecated_carrier_spelling"; 2]);
    assert_has(&xml, &["<time symbol=\"cut\">"]);
    let short = "X:1\n%%cr ts symbol=cut\nM:2/2\nL:1/4\nK:C\n%%cr in id=\"P1-I1\" name=\"Drum\" \
                 channel=10\nC D E F|\n";
    assert_has(
        &clean_xml(short),
        &["<time symbol=\"cut\">", "<score-instrument id=\"P1-I1\">"],
    );
}

#[test]
fn overlay_ties_cross_an_opening_barline() {
    let xml = clean_xml(&tune("C4 & ^D4-|\n|:E4 & D4|"));
    assert_eq!(notes(measure(&xml, 2)), "E4 D#4");
    assert_has(measure(&xml, 2), &["<tie type=\"stop\"/>"]);
}

#[test]
fn a_slur_from_grace_notes_ends_on_its_rest() {
    let xml = clean_xml(&tune("C ({g}z) D E|"));
    assert_eq!(count(&xml, "<slur type=\"start\""), 1);
    let rest = xml.split("<rest/>").nth(1).expect("a rest");
    let rest = rest.split("</note>").next().expect("a note");
    assert_has(rest, &["<slur type=\"stop\""]);
}

#[test]
fn tempo_text_keeps_the_order_it_was_written_in() {
    let (xml, _) = xml_and_codes(&tune("C D E F|[Q:\"Allegro\" ma non troppo] G A B c|"));
    assert_has(&xml, &["<words>Allegro ma non troppo</words>"]);
}

#[test]
fn ending_numbers_that_cannot_be_are_reported() {
    let (xml, codes) = xml_and_codes(&tune("|:C4|[3-1 D4:|[0-2 E4|]"));
    assert_has(&xml, &["<ending number=\"1,2,3\" type=\"start\">"]);
    assert!(!xml.contains("number=\"\""), "{xml}");
    assert!(
        codes.contains(&"abc.music.invalid_repeat_ending"),
        "{codes:?}"
    );
}

#[test]
fn text_blocks_can_have_blank_lines() {
    let block = "CDEF|\n%%begintext\nOne\n\nTwo\n%%endtext\nGABc|";
    assert_eq!(count(&clean_xml(&tune(block)), "<measure "), 2);
    // Without its end, the block stops at the blank line as the tune does.
    let open = tune("CDEF|\n%%begintext\nOne\n\n") + &tune("GABc|") + "%%endtext\n";
    assert_eq!(notes(&xml_and_codes(&open).0), "C4 D4 E4 F4");
}

#[test]
fn placed_marks_of_chord_notes_are_written_before_the_chord() {
    let written = rewrite(&tune("[I:cr dp=a][C!f!E] G A B|"));
    assert_has(&written, &["[I:cr dp=a]!f![CE]2 G2"]);
    assert_stable(&written);
}

#[test]
fn overlay_chords_and_their_tuplets_are_written_whole() {
    let written = rewrite(&tune("C2 D2 & (3[CE][DF][EG] z2|"));
    assert_has(&written, &["& (3:2:3[CE]2 [DF]2 [EG]2 z4"]);
    assert_stable(&written);
    let written = rewrite(&tune("C2 D2 & [C!trill!(E]2 [D)F]2|"));
    assert_has(&written, &["!trill!"]);
    assert_eq!(count(&clean_xml(&written), "<slur "), 2, "{written}");
    assert_stable(&written);
}

#[test]
fn section_labels_with_brackets_have_their_own_line() {
    let written = rewrite("X:1\nM:4/4\nL:1/4\nQ:\"a]b\" 1/4=120\nK:C\nP:A[1]\nC D E F|\n");
    assert_has(&written, &["\nP:A[1]\n"]);
    assert_stable(&written);
}

#[test]
fn header_key_modifiers_go_to_the_first_voice_there_is() {
    // Voices of the header, and a voice that only the body names.
    let abc = "X:1\nM:4/4\nL:1/4\nV:S\nV:B\nK:C octave=1\nV:S\nC D E F|\nV:B\nC D E F|\n";
    let written = rewrite(abc);
    assert!(!written.contains("V:1"), "{written}");
    assert_stable(&written);
    let xml = clean_xml("X:1\nM:4/4\nL:1/4\nK:C clef=bass\nV:Bass\nC,4|\n");
    assert_eq!(count(&xml, "<part "), 1);
    assert_has(&xml, &["<sign>F</sign>"]);
}

#[test]
fn voice_names_are_text_strings() {
    let xml = clean_xml("X:1\nV:1 name=\"Fl\\\"ote\"\nK:C\nC|\n");
    assert_has(&xml, &["<part-name>Fl\u{f6}te</part-name>"]);
}

#[test]
fn chords_and_grace_groups_nest_to_a_limit() {
    let nested = tune(&format!("{}C{}|", "[{".repeat(20_000), "}]".repeat(20_000)));
    let report = parse_document(&nested, ParseOptions::default());
    assert!(!report.diagnostics.is_empty());
}

#[test]
fn a_change_back_to_the_header_key_and_meter_is_written() {
    let abc = "X:1\nM:4/4\nL:1/4\nK:D\nV:1\nD4|F4|\nV:2\n\
               [I:cr ik fifths=0][I:cr im display=3/4] C3|[K:D][M:4/4] F4|\n";
    let xml = clean_xml(abc);
    let second = xml.split("<part id=\"P2\">").nth(1).expect("two parts");
    assert_has(
        measure(second, 2),
        &["<fifths>2</fifths>", "<beats>4</beats>"],
    );
    assert_eq!(notes(measure(second, 2)), "F#4");
}

#[test]
fn grace_notes_at_a_bar_end_go_with_the_right_note() {
    // A marked group in mid-measure says nothing about the next one.
    let xml = clean_xml(&tune("C[I:cr ag]{de} D E {fg}|A4|"));
    assert_eq!(notes(measure(&xml, 1)), "C4 ~D5 ~E5 D4 E4");
    assert_eq!(notes(measure(&xml, 2)), "~F5 ~G5 A4");
    // The notes of a chord count once towards a full measure.
    let xml = clean_xml(&tune("[CEG] D {g}|E F G A|"));
    assert_eq!(notes(measure(&xml, 2)), "~G5 E4 F4 G4 A4");
}

#[test]
fn quoted_measure_numbers_and_invisible_grace_rests_are_kept() {
    let written = rewrite(&tune("[I:cr mn n=\"\\\"0\\\"\"] C D E F|"));
    assert_has(&written, &["[I:cr mn n=\"\\\"0\\\"\"]"]);
    assert_stable(&written);
    assert_has(&rewrite(&tune("{x}C D E F|")), &["{x}C2"]);
}

#[test]
fn tuplets_that_cross_a_bar_line_keep_their_numbers() {
    let mark = |id: u32, role: &str| format!("[I:cr tu id={id} actual=3 normal=2 role={role}]");
    let xml = clean_xml(&tune(&format!(
        "{}C {}D|{}E {}F|",
        mark(1, "start"),
        mark(2, "start"),
        mark(2, "stop"),
        mark(1, "stop")
    )));
    let second = measure(&xml, 2);
    let stop = |n: u32| second.find(&format!("<tuplet type=\"stop\" number=\"{n}\"/>"));
    assert!(stop(2).is_some() && stop(2) < stop(1), "{second}");
}

#[test]
fn a_change_that_every_voice_has_is_written_once() {
    let abc = |first: &str, second: &str| {
        format!(
            "X:1\n%%score {{P1 P1#5}}\nM:3/4\nL:1/4\nK:C\nV:P1\nc3|{first} c2|c2|\n\
             V:P1#5 clef=bass\nC,3|{second} C,2|C,2|\n"
        )
    };
    let xml = clean_xml(&abc("[M:2/4][K:G]", "[M:2/4][K:G]"));
    let second = measure(&xml, 2);
    assert_eq!(count(second, "<time>"), 1, "{second}");
    assert_eq!(count(second, "<key>"), 1, "{second}");
    let xml = clean_xml(&abc("[K:exp ^f]", "[K:exp ^f]"));
    assert_eq!(count(measure(&xml, 2), "<key>"), 1);
    // Voices that differ each write their own.
    let xml = clean_xml(&abc("[M:2/4][K:G]", "[M:2/4][K:D]"));
    assert_eq!(count(measure(&xml, 2), "<key>"), 2);
}

#[test]
fn a_note_has_one_tie_element_of_each_type() {
    let xml = clean_xml(&tune("[C-C-] [CC] z2|"));
    for note in xml.split("<note>").skip(1) {
        assert!(count(note, "<tie type=\"start\"/>") <= 1, "{note}");
        assert!(count(note, "<tie type=\"stop\"/>") <= 1, "{note}");
    }
}

#[test]
fn octaves_that_musicxml_does_not_have_are_reported() {
    let (xml, codes) = xml_and_codes(&tune("C,,,,, c'''''|"));
    assert_eq!(notes(&xml), "C0 C9");
    assert_eq!(codes, ["abc.musicxml.pitch.octave_out_of_range"; 2]);
}

#[test]
fn xml_ids_are_valid_and_unique() {
    let abc = "X:1\nL:1/4\nK:C\n%%cr in id=\"1 2\" name=\"Snare\" channel=10\n\
               %%cr in id=\"P1\" name=\"Kick\" channel=10\n[I:cr ni id=\"1 2\"]C \
               [I:cr ni id=\"P1\"]D|\n";
    let xml = clean_xml(abc);
    let ids: Vec<&str> = xml
        .split("<score-instrument id=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    assert_eq!(ids, ["P1_2", "P1_3"]);
    for id in ids {
        assert_eq!(count(&xml, &format!("<instrument id=\"{id}\"/>")), 1);
    }
}

#[test]
fn chord_symbols_name_their_staff() {
    let abc = "X:1\n%%score {P1 P1#2}\nM:4/4\nL:1/4\nK:C\nV:P1\nC D E F|\nV:P1#2 clef=bass\n\"G7\"G, A, B, C|\n";
    assert_has(&clean_xml(abc), &["<staff>2</staff></harmony>"]);
}

#[test]
fn engraving_knows_the_parts_meter_and_tremolos() {
    let abc = "X:1\nM:4/4\nL:1/8\nK:C\nV:1\nCDEF GABC|\nV:2\n[I:cr im display=6/8]CDEFGA|\n";
    let xml = engraved(abc);
    let second = xml.split("<part id=\"P2\">").nth(1).expect("two parts");
    assert_eq!(count(second, ">begin</beam>"), 2, "{second}");
    let tremolo = "X:1\nM:4/4\nL:1/8\nK:C\n!musicxml-tremolo-start-2-tm-2-1!C \
                   !musicxml-tremolo-stop-2-tm-2-1!E z6|\n";
    let xml = engraved(tremolo);
    assert_eq!(count(&xml, "<type>quarter</type>"), 2);
    assert!(!xml.contains("<beam"), "{xml}");
}

#[cfg(feature = "musicxml-reader")]
mod reading_musicxml {
    use super::*;
    use crate::{complete_score_for_abc, read_musicxml, write_musicxml};

    /// A one-part score: `attributes` go after `<divisions>`, `music` after them.
    fn part(attributes: &str, music: &str) -> String {
        format!(
            "<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\">\
         <part-name>P</part-name></score-part></part-list><part id=\"P1\">\
         <measure number=\"1\"><attributes><divisions>18</divisions>{attributes}\
         </attributes>{music}</measure></part></score-partwise>"
        )
    }

    fn note(pitch: &str, duration: u32, rest: &str) -> String {
        format!(
            "<note><pitch><step>{pitch}</step><octave>4</octave></pitch>\
         <duration>{duration}</duration><voice>1</voice>{rest}</note>"
        )
    }

    /// What `croma read` and `croma musicxml2abc` give for `xml`.
    fn read(xml: &str) -> (String, String) {
        let mut score = read_musicxml(xml).value;
        let written = compact(&write_musicxml(&score).musicxml);
        complete_score_for_abc(&mut score);
        (written, write_abc(&score, AbcWriteOptions::default()))
    }

    #[test]
    fn an_unreasonable_staff_count_is_capped() {
        let report = read_musicxml(&part("<staves>1000000000</staves>", &note("C", 18, "")));
        assert!(!report.diagnostics.is_empty());
        assert!(report.value.parts[0].staves.len() <= 64);
    }

    #[test]
    fn divisions_last_and_differ_between_parts() {
        let measures = |d: u32| {
            format!(
                "<measure number=\"1\"><attributes><divisions>1</divisions></attributes>{}</measure>\
             <measure number=\"2\"><attributes><divisions>{d}</divisions></attributes>{}</measure>\
             <measure number=\"3\">{}</measure>",
                note("C", 4, ""),
                note("D", 1, ""),
                note("E", 1, "")
            )
        };
        let xml = format!(
            "<score-partwise><part-list><score-part id=\"P1\"/><score-part id=\"P2\"/></part-list>\
         <part id=\"P1\">{}</part><part id=\"P2\">{}</part></score-partwise>",
            measures(1),
            measures(4)
        );
        let (xml, abc) = read(&xml);
        assert_has(&abc, &["C8 | D2 | E2", "C8 | D/ | E/"]);
        assert_eq!(count(&xml, "<divisions>4</divisions>"), 2);
        assert_eq!(count(&xml, "<duration>16</duration>"), 2);
    }

    #[test]
    fn a_backup_with_fine_divisions_is_exact() {
        let voice2 = note("E", 1, "").replace("<voice>1", "<voice>2");
        let music = format!(
            "{}<backup><duration>1</duration></backup>{voice2}",
            note("C", 3, "")
        );
        let xml = part("", &music).replace(">18</divisions>", ">16384</divisions>");
        let (xml, _) = read(&xml);
        assert_has(&xml, &["<backup><duration>3<", "<forward><duration>2<"]);
    }

    #[test]
    fn nested_tuplets_keep_their_ratios() {
        let tuplet = |step: &str, duration: u32, (actual, normal): (u32, u32), marks: &str| {
            let time = format!(
                "<type>eighth</type><time-modification><actual-notes>{actual}</actual-notes>\
             <normal-notes>{normal}</normal-notes></time-modification>{marks}"
            );
            note(step, duration, &time)
        };
        let mark = |kind: &str, n: u32| {
            format!("<notations><tuplet type=\"{kind}\" number=\"{n}\"/></notations>")
        };
        let music = [
            tuplet("C", 6, (3, 2), &mark("start", 1)),
            tuplet("D", 4, (9, 4), &mark("start", 2)),
            tuplet("E", 4, (9, 4), ""),
            tuplet("F", 4, (9, 4), &mark("stop", 2)),
            tuplet("G", 6, (3, 2), &mark("stop", 1)),
        ]
        .concat();
        let (xml, abc) = read(&part("", &music));
        assert_eq!(count(&xml, "<type>eighth</type>"), 5);
        assert_eq!(
            count(&xml, "<actual-notes>9</actual-notes><normal-notes>4<"),
            3
        );
        assert_eq!(
            count(&xml, "<actual-notes>3</actual-notes><normal-notes>2<"),
            2
        );
        assert_has(&abc, &["(3:2:5C (3:2:3D E F G"]);
    }

    #[test]
    fn a_part_whose_only_voice_is_not_1() {
        let music = note("C", 72, "").replace("<voice>1", "<voice>2")
            + "<barline location=\"right\"><bar-style>light-heavy</bar-style>\
           <repeat direction=\"backward\"/></barline>";
        let attributes = "<clef><sign>F</sign><line>4</line></clef>\
                      <transpose><chromatic>-2.0</chromatic><octave-change>-1</octave-change>\
                      </transpose>";
        let (_, abc) = read(&part(attributes, &music));
        assert_has(&abc, &["clef=bass", "%%MIDI transpose -14", " :|"]);
        assert!(!abc.contains("%%score"), "{abc}");
    }

    #[test]
    fn a_key_change_reaches_every_voice() {
        let two = |alter: &str| {
            let high =
                note("F", 72, "<staff>1</staff>").replace("</step>", &format!("</step>{alter}"));
            let low = high
                .replace("<voice>1", "<voice>2")
                .replace("<staff>1", "<staff>2");
            format!("{high}<backup><duration>72</duration></backup>{low}")
        };
        let sharp = two("<alter>1</alter>");
        let change = "<attributes><key><fifths>1</fifths></key></attributes>";
        let music = format!("{}</measure><measure number=\"2\">{change}{sharp}", two(""));
        let (_, abc) = read(&part(
            "<key><fifths>0</fifths></key><staves>2</staves>",
            &music,
        ));
        assert_eq!(count(&abc, "[K:G] F8"), 2, "{abc}");
    }

    #[test]
    fn a_change_in_a_bar_where_a_voice_is_silent_stays_there() {
        let second = "<backup><duration>2</duration></backup>";
        let low = "<note><pitch><step>C</step><octave>3</octave></pitch><duration>2</duration><voice>5</voice><type>half</type><staff>2</staff></note>";
        let high = "<note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>half</type><staff>1</staff></note>";
        let change = "<attributes><key><fifths>1</fifths></key><time><beats>2</beats><beat-type>4</beat-type></time></attributes>";
        let xml = format!(
            "<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\"><part-name>P</part-name></score-part></part-list><part id=\"P1\"><measure number=\"1\"><attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><staves>2</staves></attributes>{high}{high}</measure><measure number=\"2\">{change}{high}</measure><measure number=\"3\">{high}{second}{low}</measure></part></score-partwise>"
        );
        let (_, abc) = read(&xml);
        assert!(abc.contains("y | [K:G] [M:2/4] y | C,"), "{abc}");
        let (again, _) = xml_and_codes(&abc);
        let last = measure(&again, 3);
        assert!(
            !last.contains("<time>") && !last.contains("<key>"),
            "{last}"
        );
    }

    #[test]
    fn a_tie_that_stops_nowhere_does_not_alter_the_next_note() {
        let flat = "<note><pitch><step>A</step><alter>-1</alter><octave>4</octave></pitch><duration>72</duration><tie type=\"start\"/><voice>1</voice><type>whole</type><accidental>flat</accidental></note>";
        let xml = part(
            "",
            &format!(
                "{flat}</measure><measure number=\"2\">{}",
                note("A", 72, "")
            ),
        );
        let (_, abc) = read(&xml);
        assert_eq!(notes(&xml_and_codes(&abc).0), "Ab4 A4", "{abc}");
    }

    #[test]
    fn repeats_and_endings_as_other_programs_write_them() {
        let music = format!(
            "<barline location=\"left\"><ending number=\"1\" type=\"start\">1.</ending>\
         <repeat direction=\"forward\"/></barline>{}<barline location=\"right\">\
         <ending number=\"1\" type=\"stop\"/><repeat direction=\"backward\"/></barline>",
            note("C", 72, "")
        );
        let (xml, abc) = read(&part("", &music));
        assert_eq!(count(&xml, "<ending number=\"1\""), 2);
        assert_has(&xml, &["direction=\"forward\"", "direction=\"backward\""]);
        assert_has(&abc, &["|:", "[1", ":|"]);
    }

    #[test]
    fn a_tempo_direction_may_name_a_voice() {
        let music = "<direction><direction-type><metronome><beat-unit>quarter</beat-unit>\
                 <per-minute>120</per-minute></metronome></direction-type><voice>1</voice>\
                 <sound tempo=\"120\"/></direction>"
            .to_owned()
            + &note("C", 18, "");
        assert_has(&read(&part("", &music)).1, &["\nQ:1/4=120\n"]);
    }

    #[test]
    fn key_steps_need_no_key_accidental() {
        let key = "<key><key-step>B</key-step><key-alter>-1.0</key-alter>\
               <key-step>F</key-step><key-alter>1</key-alter></key>";
        assert_has(&read(&part(key, &note("C", 18, ""))).1, &["\nK:C _b ^f\n"]);
    }

    #[test]
    fn chord_qualities_are_not_roots() {
        for (kind, text) in [("diminished", "Dim"), ("augmented", "Aug")] {
            let harmony = format!(
                "<harmony><root><root-step>C</root-step></root><kind text=\"{text}\">{kind}</kind>\
             </harmony>"
            );
            let (xml, _) = read(&part("", &(harmony.clone() + &note("C", 18, ""))));
            assert_has(&xml, &[&harmony]);
        }
    }

    #[test]
    fn elided_syllables_stay_together() {
        let lyric = "<lyric number=\"1\"><syllabic>single</syllabic><text>l'a</text>\
                 <elision>\u{203f}</elision><syllabic>begin</syllabic><text>mor</text></lyric>";
        let end = "<lyric number=\"1\"><syllabic>end</syllabic><text>e</text></lyric>";
        let (_, abc) = read(&part("", &(note("C", 18, lyric) + &note("D", 18, end))));
        assert_has(&abc, &["w:l'a\u{203f}mor- e"]);
    }

    #[test]
    fn words_are_escaped_in_music_lines() {
        let music = "<direction><direction-type><words>50% \"slower\"</words></direction-type>\
                 </direction>"
            .to_owned()
            + &note("C", 18, "")
            + &note("D", 18, "");
        let (xml, abc) = read(&part("", &music));
        let again = clean_xml(&abc);
        assert_eq!(notes(&again), notes(&xml));
        assert_has(&again, &["50% &quot;slower&quot;"]);
    }

    #[test]
    fn meters_that_mix_additive_and_plain_parts() {
        let additive = "<beats>2+3</beats><beat-type>8</beat-type>";
        let plain = "<beats>3</beats><beat-type>4</beat-type>";
        for time in [format!("{additive}{plain}"), format!("{plain}{additive}")] {
            let time = format!("<time>{time}</time>");
            assert_has(&read(&part(&time, &note("C", 18, ""))).0, &[&time]);
        }
    }

    #[test]
    fn many_part_groups_are_read_quickly() {
        // Comparing every pair of groups part by part needed minutes for this.
        let count = 400;
        let group = |n: u32, kind: &str| format!("<part-group number=\"{n}\" type=\"{kind}\"/>");
        let mut list: String = (1..=count).map(|n| group(n, "start")).collect();
        list += &(1..=count)
            .map(|n| format!("<score-part id=\"P{n}\"/>"))
            .collect::<String>();
        list.extend((1..=count).rev().map(|n| group(n, "stop")));
        let xml = format!("<score-partwise><part-list>{list}</part-list></score-partwise>");
        read_musicxml(&xml);
    }

    #[test]
    fn dots_beyond_what_fits_are_ignored() {
        let dots = "<dot/>".repeat(40);
        let grace = format!(
            "<note><grace/><pitch><step>C</step><octave>4</octave></pitch><type>quarter</type>{dots}\
         </note>"
        );
        let (_, abc) = read(&part("", &(grace + &note("D", 18, ""))));
        assert_has(&abc, &["{C4294967295/2147483648}D2"]);
    }

    #[test]
    fn a_note_can_have_several_notations() {
        let marks = "<notations><slur type=\"start\" number=\"1\"/></notations>\
                 <notations><articulations><staccato/></articulations></notations>";
        let stop = "<notations><slur type=\"stop\" number=\"1\"/></notations>";
        let (_, abc) = read(&part("", &(note("C", 18, marks) + &note("D", 18, stop))));
        assert_has(&abc, &["C2 D2)"]);
        assert!(abc.contains('.') || abc.contains("!staccato!"), "{abc}");
    }

    #[test]
    fn a_forward_after_a_clef_is_only_a_gap() {
        let clef = "<attributes><clef><sign>F</sign></clef></attributes>";
        let music = format!(
            "{}{clef}<forward><duration>18</duration></forward>{}",
            note("C", 18, ""),
            note("D", 18, "")
        );
        let (xml, _) = read(&part("", &music));
        assert!(!xml.contains("<backup>"), "{xml}");
        // An F clef without a line is on the fourth.
        assert_has(&xml, &["<sign>F</sign><line>4</line>", "<forward>"]);
    }

    #[test]
    fn a_forward_belongs_to_the_voice_that_follows_it() {
        let voice2 = note("E", 36, "").replace("<voice>1", "<voice>2");
        for named in ["", "<voice>2</voice>"] {
            let music = format!(
                "{}<backup><duration>18</duration></backup>\
                 <forward><duration>36</duration>{named}</forward>{voice2}",
                note("C", 18, "")
            );
            let (_, abc) = read(&part("", &music));
            assert_eq!(count(&abc, "[I:cr mf]"), 1, "{abc}");
            assert_has(&abc, &["\nC2\n", "[I:cr mf]x4 E4"]);
        }
    }

    #[test]
    fn harmony_belongs_to_the_note_it_stands_before() {
        let harmony =
            "<harmony><root><root-step>G</root-step></root><kind>dominant</kind></harmony>";
        let voice2 = note("E", 18, "").replace("<voice>1", "<voice>2");
        let music = format!(
            "{}<backup><duration>18</duration></backup>{harmony}{voice2}",
            note("C", 18, "")
        );
        let (_, abc) = read(&part("", &music));
        assert_has(&abc, &["\"G7\"E2"]);
    }

    #[test]
    fn degrees_do_not_become_part_of_the_root_or_the_quality() {
        for (step, kind, value, alter) in [
            ("F", "major", 11, 1),
            ("C", "major", 9, 0),
            ("C", "major", 9, -1),
            ("C", "minor", 7, 0),
            ("C", "dominant", 9, 0),
        ] {
            let harmony = format!(
                "<harmony><root><root-step>{step}</root-step></root><kind>{kind}</kind>\
                 <degree><degree-value>{value}</degree-value><degree-alter>{alter}</degree-alter>\
                 <degree-type>add</degree-type></degree></harmony>"
            );
            let (xml, abc) = read(&part("", &(harmony.clone() + &note("C", 18, ""))));
            for xml in [xml, clean_xml(&abc)] {
                assert_has(
                    &xml,
                    &[&compact(&harmony.replace(&" ".repeat(17), "")).replace("</harmony>", "")],
                );
            }
        }
    }

    #[test]
    fn words_beside_a_sound_without_a_tempo_are_kept() {
        let words = "<direction><direction-type><words>dolce</words></direction-type>\
                 <sound dynamics=\"60\"/></direction>";
        let (_, abc) = read(&part("", &(words.to_owned() + &note("C", 18, ""))));
        assert_has(&abc, &["dolce"]);
    }

    #[test]
    fn part_groups_are_limited() {
        let group = |n: u32, kind: &str| {
            format!(
                "<part-group number=\"{n}\" type=\"{kind}\">\
                                          <group-symbol>bracket</group-symbol></part-group>"
            )
        };
        let mut list: String = (1..=5000).map(|n| group(n, "start")).collect();
        list += "<score-part id=\"P1\"/>";
        list.extend((1..=5000).rev().map(|n| group(n, "stop")));
        let xml = format!("<score-partwise><part-list>{list}</part-list></score-partwise>");
        let report = read_musicxml(&xml);
        assert_eq!(
            report.diagnostics[0].code,
            "musicxml.read.too_many_part_groups"
        );
    }

    #[test]
    fn an_earlier_tuplet_keeps_its_ratio() {
        let tuplet = |ratio: (u32, u32), marks: &str| {
            let time = format!(
                "<type>eighth</type><time-modification><actual-notes>{}</actual-notes>\
             <normal-notes>{}</normal-notes></time-modification><notations>{marks}</notations>",
                ratio.0, ratio.1
            );
            note("C", 4, &time)
        };
        let mark = |kind: &str, n: u32| format!("<tuplet type=\"{kind}\" number=\"{n}\"/>");
        let both = mark("start", 1) + &mark("start", 2);
        let music = [
            tuplet((9, 4), &mark("start", 1)),
            tuplet((9, 4), &mark("stop", 1)),
            tuplet((9, 4), &both),
            tuplet((9, 4), &mark("stop", 2)),
            tuplet((3, 2), ""),
            tuplet((3, 2), &mark("stop", 1)),
        ]
        .concat();
        let (xml, _) = read(&part("", &music));
        assert_eq!(count(&xml, "<actual-notes>9</actual-notes>"), 4, "{xml}");
    }
}

/// Under an octave line a stem points by where its note is printed, up to the
/// note the line ends on and across a barline.
#[test]
fn stems_under_an_octave_line_follow_the_printed_note() {
    let stems = |notes: &str| {
        let source = format!("X:1\nM:4/4\nL:1/4\nK:C\n{notes}\n");
        engraved(&source)
            .split("<stem>")
            .skip(1)
            .map(|rest| rest.starts_with("up"))
            .collect::<Vec<_>>()
    };
    let printed = stems("c E F G | A G [EG] c |");
    // The chord writes its stem on both notes.
    assert_eq!(
        printed,
        [false, true, true, true, true, true, true, true, false]
    );
    assert_eq!(stems("c !8va(!e f g | a g !8va)![eg] c |"), printed);
    assert_eq!(
        stems("c !15ma(!e' f' g' | a' g' !15ma)![e'g'] c |"),
        printed
    );
    assert_eq!(stems("c !8vb(!E, F, G, | A, G, !8vb)![E,G,] c |"), printed);
    assert_eq!(stems("c !8va(!!8va)!e F G | A G [EG] c |"), printed);
    // The line may start and end on spaces, which are no notes.
    assert_eq!(stems("c !8va(!y e f g | a g [eg] !8va)!y c |"), printed);
}

/// Graces after the last note of a tune need no bar line to be kept.
#[test]
fn graces_that_end_a_tune_go_with_its_last_note() {
    for notes in [
        "!trill!A4({GA})",
        "!trill!A4{GA}",
        "A4[I:cr ag]{GA}",
        "A8 {GA}",
    ] {
        for end in ["", "\n", "|", "|]\n"] {
            let source = format!("X:1\nM:4/4\nL:1/8\nK:C\n{notes}{end}");
            let export = export_musicxml(&source).expect("export succeeds");
            let xml = export.musicxml;
            assert_eq!(count(&xml, "<grace"), 2, "{source:?}");
        }
    }
}

/// A chord diagram is part of a `<harmony>`; a symbol that is not one has none.
#[test]
fn a_chord_diagram_that_cannot_be_written_is_reported() {
    let warnings = |notes: &str| {
        let source = format!("X:1\nM:4/4\nL:1/4\nK:C\n{notes}|\n");
        let export = export_musicxml(&source).expect("export succeeds");
        export.diagnostics.len()
    };
    assert_eq!(warnings("\"C\"!frets-x32010!C4"), 0);
    assert_eq!(warnings("\"NC\"!frets-x32010!C4"), 1);
    assert_eq!(warnings("\"NC\"\"C\"!frets-none!!frets-x32010!C4"), 0);
}
