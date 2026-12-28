//! Chord diagrams: the `<frame>` of a `<harmony>`.
//!
//! In ABC the decoration `!frets-x32010!` on the note of a chord symbol draws
//! its diagram: one fret a string from the lowest to the highest, `0` open and
//! `x` not played, with dashes between them when one needs two digits
//! (`!frets-x-10-12-12-11-10!`). The fingers may follow a slash, one character
//! a string: `!frets-133211/134211!`, with `T` for the thumb and `-` for none.
//! A finger on several strings of one fret is a barre; `b` at both of its ends
//! is a barre with no finger named. `!frets-none!` passes over one of several
//! chord symbols on a note.

use crate::model::EventAttachments;

use super::MusicXmlWriter;

const PREFIX: &str = "frets-";
/// `!frets-none!`.
pub(super) const NONE: &str = "frets-none";
const MOST_STRINGS: usize = 12;
const HIGHEST_FRET: u8 = 36;
/// The rows of a diagram that needs no more.
const USUAL_ROWS: u8 = 4;

/// One string of a diagram, from the lowest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct FrameString {
    /// `None` is not played, and 0 is open.
    pub(super) fret: Option<u8>,
    /// `1` to `5`, `T`, or `b` for an end of a barre with no finger named.
    pub(super) finger: Option<char>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ChordFrame {
    pub(super) strings: Vec<FrameString>,
}

pub(super) fn is_frame_decoration(name: &str) -> bool {
    name == NONE || ChordFrame::from_decoration(name).is_some()
}

impl ChordFrame {
    pub(super) fn from_decoration(name: &str) -> Option<Self> {
        let written = name.strip_prefix(PREFIX)?;
        let (frets, fingers) = match written.split_once('/') {
            Some((frets, fingers)) => (frets, Some(fingers)),
            None => (written, None),
        };
        let fret = |text: &str| match text {
            "x" | "X" => Some(None),
            _ if text.bytes().all(|byte| byte.is_ascii_digit()) => {
                let fret = text.parse::<u8>().ok()?;
                (fret <= HIGHEST_FRET).then_some(Some(fret))
            }
            _ => None,
        };
        let frets: Vec<Option<u8>> = if frets.contains('-') {
            frets.split('-').map(fret).collect::<Option<_>>()?
        } else {
            frets
                .chars()
                .map(|one| fret(one.encode_utf8(&mut [0; 4])))
                .collect::<Option<_>>()?
        };
        let fingers: Vec<Option<char>> = match fingers {
            Some(fingers) => fingers.chars().map(finger).collect::<Option<_>>()?,
            None => vec![None; frets.len()],
        };
        let frame = Self {
            strings: std::iter::zip(&frets, &fingers)
                .map(|(fret, finger)| FrameString {
                    fret: *fret,
                    finger: *finger,
                })
                .collect(),
        };
        (frets.len() == fingers.len() && frame.is_drawn()).then_some(frame)
    }

    /// Whether there is something to draw.
    pub(super) fn is_drawn(&self) -> bool {
        (1..=MOST_STRINGS).contains(&self.strings.len())
            && self.strings.iter().any(|string| string.fret.is_some())
            && self
                .strings
                .iter()
                .all(|string| string.fret.is_none_or(|fret| fret <= HIGHEST_FRET))
    }

    #[cfg(feature = "musicxml-reader")]
    pub(super) fn to_decoration(&self) -> String {
        let frets: Vec<String> = self
            .strings
            .iter()
            .map(|string| match string.fret {
                Some(fret) => fret.to_string(),
                None => "x".to_owned(),
            })
            .collect();
        // One fret alone would read as its digits.
        let apart = frets.iter().any(|fret| fret.len() > 1) && frets.len() > 1;
        let mut name = format!("{PREFIX}{}", frets.join(if apart { "-" } else { "" }));
        if self.strings.iter().any(|string| string.finger.is_some()) {
            name.push('/');
            name.extend(
                self.strings
                    .iter()
                    .map(|string| string.finger.unwrap_or('-')),
            );
        }
        name
    }

    /// The first fret drawn, and how many.
    fn window(&self) -> (u8, u8) {
        let pressed = || {
            self.strings
                .iter()
                .filter_map(|string| string.fret)
                .filter(|fret| *fret > 0)
        };
        let highest = pressed().max().unwrap_or(0);
        let first = if highest <= USUAL_ROWS {
            1
        } else {
            pressed().min().unwrap_or(1)
        };
        (first, USUAL_ROWS.max((highest + 1).saturating_sub(first)))
    }

    /// Whether string `at` starts or stops a barre.
    fn barre(&self, at: usize) -> Option<&'static str> {
        let one = self.strings[at];
        let finger = one.finger?;
        let fret = one.fret.filter(|fret| *fret > 0)?;
        let same =
            |string: &FrameString| string.finger == Some(finger) && string.fret == Some(fret);
        let first = self.strings.iter().position(same)?;
        let last = self.strings.iter().rposition(same)?;
        match at {
            _ if first == last => None,
            at if at == first => Some("start"),
            at if at == last => Some("stop"),
            _ => None,
        }
    }
}

/// A finger as `-`, for none, or itself.
fn finger(written: char) -> Option<Option<char>> {
    match written {
        '-' => Some(None),
        '1'..='5' | 'b' => Some(Some(written)),
        'T' | 't' => Some(Some('T')),
        _ => None,
    }
}

/// The diagram of chord symbol `index` of a note.
pub(super) fn frame_of(attachments: &EventAttachments, index: usize) -> Option<ChordFrame> {
    let name = attachments
        .decorations
        .iter()
        .map(|decoration| decoration.name.as_str())
        .filter(|name| is_frame_decoration(name))
        .nth(index)?;
    ChordFrame::from_decoration(name)
}

impl MusicXmlWriter<'_> {
    pub(super) fn write_frame(&mut self, frame: &ChordFrame) {
        let (first, rows) = frame.window();
        self.xml.start("frame", &[]);
        self.xml
            .text_element("frame-strings", &frame.strings.len().to_string());
        self.xml.text_element("frame-frets", &rows.to_string());
        if first > 1 {
            self.xml.text_element("first-fret", &first.to_string());
        }
        for (at, string) in frame.strings.iter().enumerate() {
            let Some(fret) = string.fret else {
                continue;
            };
            self.xml.start("frame-note", &[]);
            self.xml
                .text_element("string", &(frame.strings.len() - at).to_string());
            self.xml.text_element("fret", &fret.to_string());
            if let Some(finger) = string.finger.filter(|finger| *finger != 'b') {
                self.xml.text_element("fingering", &finger.to_string());
            }
            if let Some(barre) = frame.barre(at) {
                self.xml.empty("barre", &[("type", barre)]);
            }
            self.xml.end("frame-note");
        }
        self.xml.end("frame");
    }
}
