//! Pedal marks and the lines drawn over or under music: octave lines, dashes
//! and brackets. ABC 2.1 has no names for them; `!ped!`, `!ped-up!` and
//! `!8va(!` … `!8va)!` are those of abcm2ps, the rest follow their pattern.
//!
//! An octave line changes only how the notes are printed. As in MusicXML, the
//! ABC keeps the pitch that sounds.

use crate::model::{DecorationAttachment, EventAttachments, Part};

use super::direction::decoration_placement;
use super::{MeasureSequence, MusicXmlWriter};

pub(super) struct LineMark {
    element: &'static str,
    attributes: &'static [(&'static str, &'static str)],
    /// The usual side of the staff.
    pub(super) placement: &'static str,
    /// The end of a line: it comes after the note that carries it, which the
    /// line still covers.
    pub(super) is_end: bool,
}

pub(super) fn line_mark(name: &str) -> Option<LineMark> {
    const fn mark(
        element: &'static str,
        attributes: &'static [(&'static str, &'static str)],
        placement: &'static str,
        is_end: bool,
    ) -> Option<LineMark> {
        Some(LineMark {
            element,
            attributes,
            placement,
            is_end,
        })
    }
    match name {
        "ped" => mark(
            "pedal",
            &[("type", "start"), ("line", "no"), ("sign", "yes")],
            "below",
            false,
        ),
        "ped-up" => mark(
            "pedal",
            &[("type", "stop"), ("line", "no"), ("sign", "yes")],
            "below",
            false,
        ),
        "ped(" => mark(
            "pedal",
            &[("type", "start"), ("line", "yes"), ("sign", "no")],
            "below",
            false,
        ),
        "ped-change" => mark(
            "pedal",
            &[("type", "change"), ("line", "yes"), ("sign", "no")],
            "below",
            false,
        ),
        "ped)" => mark(
            "pedal",
            &[("type", "stop"), ("line", "yes"), ("sign", "no")],
            "below",
            true,
        ),
        "8va(" => mark(
            "octave-shift",
            &[("type", "down"), ("size", "8")],
            "above",
            false,
        ),
        "8vb(" => mark(
            "octave-shift",
            &[("type", "up"), ("size", "8")],
            "below",
            false,
        ),
        "15ma(" => mark(
            "octave-shift",
            &[("type", "down"), ("size", "15")],
            "above",
            false,
        ),
        "15mb(" => mark(
            "octave-shift",
            &[("type", "up"), ("size", "15")],
            "below",
            false,
        ),
        "22ma(" => mark(
            "octave-shift",
            &[("type", "down"), ("size", "22")],
            "above",
            false,
        ),
        "22mb(" => mark(
            "octave-shift",
            &[("type", "up"), ("size", "22")],
            "below",
            false,
        ),
        "8va)" => mark(
            "octave-shift",
            &[("type", "stop"), ("size", "8")],
            "above",
            true,
        ),
        "8vb)" => mark(
            "octave-shift",
            &[("type", "stop"), ("size", "8")],
            "below",
            true,
        ),
        "15ma)" => mark(
            "octave-shift",
            &[("type", "stop"), ("size", "15")],
            "above",
            true,
        ),
        "15mb)" => mark(
            "octave-shift",
            &[("type", "stop"), ("size", "15")],
            "below",
            true,
        ),
        "22ma)" => mark(
            "octave-shift",
            &[("type", "stop"), ("size", "22")],
            "above",
            true,
        ),
        "22mb)" => mark(
            "octave-shift",
            &[("type", "stop"), ("size", "22")],
            "below",
            true,
        ),
        "dashes(" => mark("dashes", &[("type", "start")], "below", false),
        "dashes)" => mark("dashes", &[("type", "stop")], "below", true),
        "bracket(" => mark("bracket", &[("type", "start")], "above", false),
        "bracket)" => mark("bracket", &[("type", "stop")], "above", true),
        _ => None,
    }
}

/// How many diatonic steps under its pitch an octave line prints a note, for
/// the decoration that starts it; 0 for the one that ends it.
pub(super) fn octave_line_steps(name: &str) -> Option<i32> {
    Some(match name {
        "8va(" => 7,
        "8vb(" => -7,
        "15ma(" => 14,
        "15mb(" => -14,
        "22ma(" => 21,
        "22mb(" => -21,
        "8va)" | "8vb)" | "15ma)" | "15mb)" | "22ma)" | "22mb)" => 0,
        _ => return None,
    })
}

impl<'score> MusicXmlWriter<'score> {
    pub(super) fn write_line_mark(
        &mut self,
        decoration: &DecorationAttachment,
        mark: &LineMark,
        sequence: &MeasureSequence<'score>,
        part: &Part,
    ) {
        let placement = decoration_placement(decoration, mark.placement);
        let staff = sequence.staff.value.to_string();
        let mut attributes = mark.attributes.to_vec();
        if mark.element == "bracket" {
            // The hooks point at the staff.
            let hook = if placement == "above" { "down" } else { "up" };
            attributes.push(("line-end", hook));
            attributes.push(("line-type", "solid"));
        }
        // Lines on two staves may overlap, and a number tells them apart.
        if sequence.staff.value > 1 {
            attributes.push(("number", &staff));
        }
        self.xml.start("direction", &[("placement", placement)]);
        self.xml.start("direction-type", &[]);
        self.xml.empty(mark.element, &attributes);
        self.xml.end("direction-type");
        self.xml.text_element("voice", &sequence.voice_number);
        if part.staves.len() > 1 {
            self.xml.text_element("staff", &staff);
        }
        self.xml.end("direction");
    }

    /// The lines that end with the note just written.
    pub(super) fn write_line_ends(
        &mut self,
        attachments: &EventAttachments,
        sequence: &MeasureSequence<'score>,
        part: &Part,
    ) {
        for decoration in &attachments.decorations {
            if let Some(mark) = line_mark(&decoration.name).filter(|mark| mark.is_end) {
                self.write_line_mark(decoration, &mark, sequence, part);
            }
        }
    }
}

/// The lines open while a part is read, by element and `number`, with the name
/// that ends each.
#[cfg(feature = "musicxml-reader")]
#[derive(Default)]
pub(super) struct OpenLines(Vec<(String, String, &'static str)>);

#[cfg(feature = "musicxml-reader")]
impl OpenLines {
    /// The decoration of a `<pedal>`, `<octave-shift>`, `<dashes>` or
    /// `<bracket>`: `Ok(None)` when it needs none, an error when ABC has no
    /// word for it.
    pub(super) fn read(
        &mut self,
        element: &str,
        attribute: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<&'static str>, String> {
        let kind = attribute("type").unwrap_or_default();
        let number = attribute("number").unwrap_or_else(|| "1".to_owned());
        let open = self
            .0
            .iter()
            .position(|(of, at, _)| of == element && *at == number);
        let unknown = || Err(format!("<{element} type={kind:?}> has no ABC decoration"));
        if kind == "continue" {
            return Ok(None);
        }
        if kind == "stop" {
            return match open {
                Some(at) => Ok(Some(self.0.remove(at).2)),
                None => Err(format!("<{element} type=\"stop\"> ends no open line")),
            };
        }
        let size = attribute("size").unwrap_or_else(|| "8".to_owned());
        let with_line = attribute("line").as_deref() == Some("yes");
        let (start, end) = match (element, kind.as_str()) {
            ("pedal", "start") if with_line => ("ped(", "ped)"),
            ("pedal", "start") => ("ped", "ped-up"),
            ("pedal", "change") => {
                return Ok(Some(match open.map(|at| self.0[at].2) {
                    Some("ped-up") => "ped",
                    _ => "ped-change",
                }));
            }
            ("octave-shift", "down") => match size.as_str() {
                "8" => ("8va(", "8va)"),
                "15" => ("15ma(", "15ma)"),
                "22" => ("22ma(", "22ma)"),
                _ => return unknown(),
            },
            ("octave-shift", "up") => match size.as_str() {
                "8" => ("8vb(", "8vb)"),
                "15" => ("15mb(", "15mb)"),
                "22" => ("22mb(", "22mb)"),
                _ => return unknown(),
            },
            ("dashes", "start") => ("dashes(", "dashes)"),
            ("bracket", "start") => ("bracket(", "bracket)"),
            _ => return unknown(),
        };
        if let Some(at) = open {
            self.0.remove(at);
        }
        self.0.push((element.to_owned(), number, end));
        Ok(Some(start))
    }
}
