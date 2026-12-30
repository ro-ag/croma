use crate::model::{
    AlignedSymbolKind, AnnotationPlacementModel, DecorationAttachment, EventAttachments, Part,
    TempoBeat, TempoBeatRole, TempoModel, TextAttachment, TimedEvent, TimedEventKind,
    VoiceTimedEvent,
};

use super::frame::{self, frame_of, is_frame_decoration};
use super::lines::line_mark;
use super::notation::{DirectionSymbol, decoration_notation, symbol_direction};
use super::{MeasureSequence, MusicXmlWriter, unsupported_decoration_warning};

impl<'score> MusicXmlWriter<'score> {
    pub(crate) fn write_initial_directions(&mut self, is_first_part: bool) {
        // Score-level directions (tempo and preserved `%%` directives) belong to
        // the score once, not to every part. With one part per voice, emitting
        // them in each part duplicated them N times. `W:` post-tune verses are
        // emitted separately as score-header credits (see `write_credits`).
        if !is_first_part {
            return;
        }
        if let Some(tempo_model) = &self.score.metadata.tempo_model {
            self.write_tempo_direction(tempo_model);
        } else if let Some(tempo) = &self.score.metadata.tempo
            && !tempo.text.trim().is_empty()
        {
            // An empty `Q:` field carries neither a numeric tempo nor a quoted
            // text string (ABC 2.1 §3.1.8), so there is nothing to print —
            // emitting a content-free <words></words> direction (which abc2xml
            // does not) would only diverge. Suppress the blank-text case.
            self.write_direction_words(&tempo.text, None, Some("1"), Some(1));
        }
        // Preserved `%%`/`%%MIDI` stylesheet directives are kept on the model
        // for round-trip/formatter use. The score-meaningful part of `%%MIDI`
        // (program/channel) is forward-translated to `<part-list>`
        // `<score-instrument>`/`<midi-instrument>` in `score.rs`; everything
        // else controls playback/formatting, not printed musical text. abc2xml
        // never renders any of them as visible staff text, so this direction
        // path must not emit them as <words> either.
    }

    /// Emit a `Q:` tempo as a MusicXML `<metronome>` direction (matching the
    /// abc2xml reference), falling back to plain `<words>` when the field has no
    /// numeric tempo. Numeric tempos also emit a `<sound tempo=...>` playback
    /// value; text-only `Q:` fields do not synthesize a default playback tempo.
    pub(crate) fn write_tempo_direction(&mut self, tempo: &TempoModel) {
        let beat_unit = (tempo.beat_role == TempoBeatRole::PrintedMetronome)
            .then(|| tempo.beat.and_then(beat_unit_model))
            .flatten();
        // A numeric tempo we cannot map to a beat unit falls back to words using
        // the raw field text, preserving prior behavior for exotic forms.
        if tempo.beat.is_some()
            && tempo.beat_role == TempoBeatRole::PrintedMetronome
            && beat_unit.is_none()
        {
            self.write_worded_tempo(tempo);
            return;
        }
        if beat_unit.is_none() && tempo.text.is_none() {
            // Nothing to print: a <direction> needs a <direction-type>, a <sound>
            // stands in the measure on its own.
            if let Some(beat) = tempo.beat {
                self.write_sound_tempo(beat);
            }
            return;
        }

        self.xml.start("direction", &[("placement", "above")]);
        if let Some(text) = &tempo.text {
            self.xml.start("direction-type", &[]);
            self.xml.text_element("words", text);
            self.xml.end("direction-type");
        }
        if let Some(unit) = &beat_unit {
            self.xml.start("direction-type", &[]);
            self.xml.start("metronome", &[]);
            self.xml.text_element("beat-unit", unit.name);
            if unit.dotted {
                self.xml.empty("beat-unit-dot", &[]);
            }
            self.xml.text_element(
                "per-minute",
                &tempo.beat.expect("beat present").bpm.to_string(),
            );
            self.xml.end("metronome");
            self.xml.end("direction-type");
        }
        if let Some(beat) = tempo.beat {
            self.write_sound_tempo(beat);
        }
        self.xml.end("direction");
    }

    fn write_sound_tempo(&mut self, beat: TempoBeat) {
        let sound_tempo = sound_tempo_qpm(beat);
        self.xml
            .empty("sound", &[("tempo", &format!("{sound_tempo:.2}"))]);
    }

    /// A numeric tempo no MusicXML beat unit fits (`Q:1/4 3/8=40`), as words with
    /// its playback speed: the field as written when it is the header's, else
    /// text and beat.
    fn write_worded_tempo(&mut self, tempo: &TempoModel) {
        let Some(beat) = tempo.beat else {
            return;
        };
        let metadata = &self.score.metadata;
        let is_header = metadata
            .tempo_model
            .as_ref()
            .is_some_and(|header| std::ptr::eq(header, tempo));
        let words = match &metadata.tempo {
            Some(raw) if is_header => raw.text.clone(),
            _ => {
                let beat = format!(
                    "{}/{}={}",
                    beat.beat_numerator, beat.beat_denominator, beat.bpm
                );
                match &tempo.text {
                    Some(text) => format!("{text} {beat}"),
                    None => beat,
                }
            }
        };
        self.xml.start("direction", &[("placement", "above")]);
        self.xml.start("direction-type", &[]);
        self.xml.text_element("words", &words);
        self.xml.end("direction-type");
        self.write_sound_tempo(beat);
        self.xml.end("direction");
    }

    /// Emit a body/inline `P:` section label as a MusicXML `<rehearsal>`
    /// direction, matching abc2xml's exact shape (all 1109 corpus occurrences use
    /// only `font-weight="bold"`). The label text is XML-escaped by
    /// `text_element_attrs`; the reader inverts this byte-for-byte.
    pub(crate) fn write_rehearsal_direction(&mut self, label: &str) {
        self.xml.start("direction", &[("placement", "above")]);
        self.xml.start("direction-type", &[]);
        self.xml
            .text_element_attrs("rehearsal", &[("font-weight", "bold")], label);
        self.xml.end("direction-type");
        self.xml.end("direction");
    }

    pub(crate) fn write_harmony_and_directions(
        &mut self,
        attachments: &EventAttachments,
        sequence: &MeasureSequence<'score>,
        part: &Part,
    ) {
        // For each chord symbol, whether it was written as one.
        let mut symbols = Vec::new();
        for symbol in &attachments.chord_symbols {
            let frame = frame_of(attachments, symbols.len());
            symbols.push(self.write_chord_symbol(symbol, frame.as_ref(), sequence, part));
        }
        for symbol in attachments
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == AlignedSymbolKind::ChordSymbol)
        {
            let frame = frame_of(attachments, symbols.len());
            let text = &symbol.text;
            symbols.push(self.write_plain_chord_symbol(text, frame.as_ref(), sequence, part));
        }
        for annotation in &attachments.annotations {
            let text = annotation_text(annotation);
            self.write_direction_words(
                text,
                annotation.placement,
                Some(sequence.voice_number.as_str()),
                Some(sequence.staff.value),
            );
        }
        // The other kinds are among the annotations and decorations already.
        for symbol in attachments
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == AlignedSymbolKind::Raw)
        {
            self.write_direction_words(
                &symbol.text,
                None,
                Some(sequence.voice_number.as_str()),
                Some(sequence.staff.value),
            );
        }
        let mut symbols = symbols.into_iter();
        for decoration in &attachments.decorations {
            if is_frame_decoration(&decoration.name) {
                // Written with its chord symbol; without one it has no place.
                let lost = match symbols.next() {
                    Some(written) => !written && decoration.name != frame::NONE,
                    None => true,
                };
                if lost {
                    self.diagnostics
                        .push(unsupported_decoration_warning(decoration));
                }
            } else if let Some(dynamic) = dynamic_decoration(decoration.name.as_str()) {
                self.write_dynamic(decoration, dynamic, sequence, part);
            } else if let Some(direction) = symbol_direction(decoration.name.as_str()) {
                self.write_direction_type(decoration, direction, sequence, part);
            } else if let Some(wedge) = wedge_decoration(decoration.name.as_str()) {
                self.write_wedge(decoration, wedge, sequence, part);
            } else if let Some(mark) = line_mark(decoration.name.as_str()) {
                // An end is written after its note.
                if !mark.is_end {
                    self.write_line_mark(decoration, &mark, sequence, part);
                }
            } else if is_suppressed_decoration(decoration.name.as_str()) {
                // No clean MusicXML equivalent (e.g. the Irish roll `~`).
                // abc2xml emits nothing; suppress without a words direction or
                // an unsupported-decoration diagnostic.
            } else if decoration_notation(decoration).is_none() {
                self.diagnostics
                    .push(unsupported_decoration_warning(decoration));
            }
        }
    }

    fn dynamic_wedge_default_placement(&self) -> &'static str {
        if self.part_has_lyrics {
            "above"
        } else {
            "below"
        }
    }

    fn write_dynamic(
        &mut self,
        decoration: &DecorationAttachment,
        dynamic: &'static str,
        sequence: &MeasureSequence<'score>,
        part: &Part,
    ) {
        self.xml.start(
            "direction",
            &[(
                "placement",
                decoration_placement(decoration, self.dynamic_wedge_default_placement()),
            )],
        );
        self.xml.start("direction-type", &[]);
        self.xml.start("dynamics", &[]);
        self.xml.empty(dynamic, &[]);
        self.xml.end("dynamics");
        self.xml.end("direction-type");
        self.xml.text_element("voice", &sequence.voice_number);
        if part.staves.len() > 1 {
            self.xml
                .text_element("staff", &sequence.staff.value.to_string());
        }
        self.xml.end("direction");
    }

    fn write_direction_type(
        &mut self,
        decoration: &DecorationAttachment,
        direction: DirectionSymbol,
        sequence: &MeasureSequence<'score>,
        part: &Part,
    ) {
        self.xml.start(
            "direction",
            &[("placement", decoration_placement(decoration, "above"))],
        );
        self.xml.start("direction-type", &[]);
        match direction {
            DirectionSymbol::Coda => self.xml.empty("coda", &[]),
            DirectionSymbol::Segno => self.xml.empty("segno", &[]),
        }
        self.xml.end("direction-type");
        self.xml.text_element("voice", &sequence.voice_number);
        if part.staves.len() > 1 {
            self.xml
                .text_element("staff", &sequence.staff.value.to_string());
        }
        self.xml.end("direction");
    }

    fn write_wedge(
        &mut self,
        decoration: &DecorationAttachment,
        wedge: &'static str,
        sequence: &MeasureSequence<'score>,
        part: &Part,
    ) {
        self.xml.start(
            "direction",
            &[(
                "placement",
                decoration_placement(decoration, self.dynamic_wedge_default_placement()),
            )],
        );
        self.xml.start("direction-type", &[]);
        self.xml.empty("wedge", &[("type", wedge)]);
        self.xml.end("direction-type");
        self.xml.text_element("voice", &sequence.voice_number);
        if part.staves.len() > 1 {
            self.xml
                .text_element("staff", &sequence.staff.value.to_string());
        }
        self.xml.end("direction");
    }

    pub(crate) fn write_direction_words(
        &mut self,
        text: &str,
        placement: Option<AnnotationPlacementModel>,
        voice: Option<&str>,
        staff: Option<u32>,
    ) {
        let placement_attr = placement.map(placement_name);
        let attrs = placement_attr.map(|placement| [("placement", placement)]);
        let attrs_slice = attrs.as_ref().map_or(&[][..], |attrs| &attrs[..]);
        self.xml.start("direction", attrs_slice);
        self.xml.start("direction-type", &[]);
        self.xml.text_element("words", text);
        self.xml.end("direction-type");
        if let Some(voice) = voice {
            self.xml.text_element("voice", voice);
        }
        if let Some(staff) = staff
            && staff > 1
        {
            self.xml.text_element("staff", &staff.to_string());
        }
        self.xml.end("direction");
    }
}

/// A MusicXML beat unit: a note-type name plus whether it carries a single dot.
struct BeatUnit {
    name: &'static str,
    dotted: bool,
}

/// Map a tempo beat fraction to a MusicXML `<beat-unit>` (with optional dot).
///
/// Plain powers of two map directly (1/4 -> quarter). A numerator of 3 over a
/// power of two is a dotted unit one power larger (3/8 -> dotted quarter). Forms
/// that do not map cleanly return `None` so the writer falls back to words.
fn beat_unit_model(beat: TempoBeat) -> Option<BeatUnit> {
    let name_for = |denominator: u32| -> Option<&'static str> {
        match denominator {
            1 => Some("whole"),
            2 => Some("half"),
            4 => Some("quarter"),
            8 => Some("eighth"),
            16 => Some("16th"),
            32 => Some("32nd"),
            64 => Some("64th"),
            _ => None,
        }
    };
    match beat.beat_numerator {
        1 => name_for(beat.beat_denominator).map(|name| BeatUnit {
            name,
            dotted: false,
        }),
        // 3/(2^k) is a dotted note one power larger, e.g. 3/8 -> dotted quarter.
        3 if beat.beat_denominator.is_multiple_of(2) => {
            name_for(beat.beat_denominator / 2).map(|name| BeatUnit { name, dotted: true })
        }
        _ => None,
    }
}

/// Quarter-notes-per-minute for a `<sound tempo>` value: `beat * 4 * bpm`.
fn sound_tempo_qpm(beat: TempoBeat) -> f64 {
    (f64::from(beat.beat_numerator) / f64::from(beat.beat_denominator)) * 4.0 * f64::from(beat.bpm)
}

fn annotation_text(annotation: &TextAttachment) -> &str {
    match annotation.placement {
        Some(_) => annotation
            .text
            .strip_prefix(['^', '_', '<', '>', '@'])
            .unwrap_or(&annotation.text),
        None => &annotation.text,
    }
}

fn placement_name(placement: AnnotationPlacementModel) -> &'static str {
    match placement {
        AnnotationPlacementModel::Above => "above",
        AnnotationPlacementModel::Below => "below",
        AnnotationPlacementModel::Left
        | AnnotationPlacementModel::Right
        | AnnotationPlacementModel::Free => "above",
    }
}

pub(super) fn decoration_placement(
    decoration: &DecorationAttachment,
    default: &'static str,
) -> &'static str {
    decoration.placement.map_or(default, placement_name)
}

pub(crate) fn part_has_lyrics(part: &Part) -> bool {
    part.voices.iter().any(|voice| {
        voice.events.iter().any(timed_event_has_lyrics)
            || voice.measures.iter().any(|measure| {
                measure
                    .overlays
                    .iter()
                    .any(|overlay| overlay.events.iter().any(voice_timed_event_has_lyrics))
            })
    })
}

fn timed_event_has_lyrics(event: &TimedEvent) -> bool {
    attachments_have_lyrics(&event.attachments)
        || match &event.kind {
            TimedEventKind::Chord(chord) => chord
                .members
                .iter()
                .any(|member| attachments_have_lyrics(&member.attachments)),
            _ => false,
        }
}

fn voice_timed_event_has_lyrics(event: &VoiceTimedEvent) -> bool {
    attachments_have_lyrics(&event.attachments)
}

fn attachments_have_lyrics(attachments: &EventAttachments) -> bool {
    !attachments.lyrics.is_empty()
}

/// Hairpin decorations (ABC 2.1 lines 1114-1121): `!crescendo(!`/`!<(!` open a
/// crescendo wedge, `!diminuendo(!`/`!>(!` a diminuendo, and the `)` forms
/// close the open wedge (MusicXML wedge type `stop`).
fn wedge_decoration(name: &str) -> Option<&'static str> {
    match name {
        "crescendo(" | "<(" => Some("crescendo"),
        "diminuendo(" | ">(" => Some("diminuendo"),
        "crescendo)" | "<)" | "diminuendo)" | ">)" => Some("stop"),
        _ => None,
    }
}

fn dynamic_decoration(name: &str) -> Option<&'static str> {
    match name {
        "p" => Some("p"),
        "pp" => Some("pp"),
        "ppp" => Some("ppp"),
        "pppp" => Some("pppp"),
        "ppppp" => Some("ppppp"),
        "pppppp" => Some("pppppp"),
        "f" => Some("f"),
        "ff" => Some("ff"),
        "fff" => Some("fff"),
        "ffff" => Some("ffff"),
        "fffff" => Some("fffff"),
        "ffffff" => Some("ffffff"),
        "mp" => Some("mp"),
        "mf" => Some("mf"),
        "sf" => Some("sf"),
        "sfp" => Some("sfp"),
        "sfpp" => Some("sfpp"),
        "fp" => Some("fp"),
        "rf" => Some("rf"),
        "rfz" => Some("rfz"),
        "sfz" => Some("sfz"),
        "sffz" => Some("sffz"),
        "fz" => Some("fz"),
        "n" => Some("n"),
        "pf" => Some("pf"),
        "sfzp" => Some("sfzp"),
        _ => None,
    }
}

/// Decorations that have no clean MusicXML equivalent and are intentionally not
/// emitted (matching abc2xml, which emits nothing). They must not fall through
/// to a `<words>` direction.
fn is_suppressed_decoration(name: &str) -> bool {
    // `~` (Irish roll / general gracing) normalizes to the canonical `roll`.
    matches!(name, "roll")
}
