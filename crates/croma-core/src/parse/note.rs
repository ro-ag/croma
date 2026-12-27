//! Note, rest, accidental, octave, length, chord, and grace parsing.

use crate::diagnostic::Span;
use crate::lower::invalid_tuplet_warning;
use crate::model::{Accidental, Fraction, RestVisibility};
use crate::parse::music::{
    MusicLineParser, empty_chord_warning, invalid_length_warning, is_note_letter,
    redundant_chord_tie_warning, trailing_chord_attachment_warning,
};
use crate::syntax::{
    AccidentalSyntax, BrokenRhythmDirection, BrokenRhythmSyntax, ChordMemberSyntax, ChordSyntax,
    GraceElementSyntax, GraceGroupSyntax, LengthSyntax, MalformedSyntax, MalformedSyntaxKind,
    MultiMeasureRestSyntax, MusicItem, MusicTokenKind, NoteSyntax, OctaveMark, OctaveMarkSyntax,
    PitchSyntax, RestSyntax, SlurDirection, SlurSyntax, SpannedNumber, TieSyntax, TupletSyntax,
};

/// How deep grace groups and chords may stand in each other. Music needs a chord
/// in a grace group at most; without a limit a hostile file overflows the stack.
const MAX_NESTING: u32 = 4;

impl<'line> MusicLineParser<'line> {
    pub(super) fn parse_note(&mut self, accidental: Option<AccidentalSyntax>) {
        let attachments = self.take_pending_attachments();
        let core_start = accidental
            .as_ref()
            .map(|accidental| accidental.span.start - self.line_offset)
            .unwrap_or(self.index);
        let start = attachments
            .span_start()
            .map(|start| start - self.line_offset)
            .unwrap_or(core_start)
            .min(core_start);
        let pitch_start = self.index;
        let Some(step) = self.bump_char() else {
            return;
        };
        let pitch_span = self.span(pitch_start, self.index);
        self.push_token(MusicTokenKind::Pitch, pitch_span);

        let octave_marks = self.parse_octave_marks();
        let length = self.parse_length_suffix();
        let end = length
            .as_ref()
            .map(|length| length.span.end - self.line_offset)
            .or_else(|| {
                octave_marks
                    .last()
                    .map(|mark| mark.span.end - self.line_offset)
            })
            .unwrap_or(self.index);
        let note = NoteSyntax {
            span: self.span(start, end),
            attachments,
            accidental,
            pitch: PitchSyntax {
                step,
                span: pitch_span,
            },
            octave_marks,
            length,
        };
        self.items.push(MusicItem::Note(note));
    }

    pub(super) fn parse_accidental_token(&mut self) -> Option<AccidentalSyntax> {
        let start = self.index;
        let sign = if self.starts_with("__") {
            self.index += 2;
            Accidental::DoubleFlat
        } else if self.starts_with("^^") {
            self.index += 2;
            Accidental::DoubleSharp
        } else {
            match self.bump_char()? {
                '_' => Accidental::Flat,
                '^' => Accidental::Sharp,
                '=' => Accidental::Natural,
                _ => return None,
            }
        };
        let span = self.span(start, self.index);
        self.push_token(MusicTokenKind::Accidental, span);
        Some(AccidentalSyntax { sign, span })
    }

    pub(super) fn parse_octave_marks(&mut self) -> Vec<OctaveMarkSyntax> {
        let mut marks = Vec::new();
        while let Some(ch @ ('\'' | ',')) = self.peek_char() {
            let start = self.index;
            self.bump_char();
            let span = self.span(start, self.index);
            self.push_token(MusicTokenKind::OctaveMark, span);
            marks.push(OctaveMarkSyntax {
                mark: if ch == '\'' {
                    OctaveMark::Raise
                } else {
                    OctaveMark::Lower
                },
                span,
            });
        }
        marks
    }

    pub(super) fn parse_rest(&mut self, visibility: RestVisibility) {
        let attachments = self.take_pending_attachments();
        let start = self.index;
        self.bump_char();
        let marker_span = self.span(start, self.index);
        self.push_token(MusicTokenKind::Rest, marker_span);
        let length = self.parse_length_suffix();
        let span = length
            .as_ref()
            .map(|length| {
                Span::new(
                    attachments.span_start().unwrap_or(marker_span.start),
                    length.span.end,
                )
            })
            .unwrap_or_else(|| {
                Span::new(
                    attachments.span_start().unwrap_or(marker_span.start),
                    marker_span.end,
                )
            });
        self.items.push(MusicItem::Rest(RestSyntax {
            span,
            attachments,
            visibility,
            marker_span,
            length,
        }));
    }

    pub(super) fn parse_multi_measure_rest(&mut self, visibility: RestVisibility) {
        self.flush_pending_attachments();
        let start = self.index;
        self.bump_char();
        let marker_span = self.span(start, self.index);
        self.push_token(MusicTokenKind::MultiMeasureRest, marker_span);
        let count = self.parse_number_token();
        if let Some(count) = count {
            self.push_token(MusicTokenKind::Length, count.span);
        }
        let span = count
            .map(|count| Span::new(marker_span.start, count.span.end))
            .unwrap_or(marker_span);
        self.items
            .push(MusicItem::MultiMeasureRest(MultiMeasureRestSyntax {
                span,
                visibility,
                marker_span,
                count,
            }));
    }

    pub(super) fn parse_chord(&mut self, recover_barline_members_as_notes: bool) {
        let attachments = self.take_pending_attachments();
        let start = attachments
            .span_start()
            .map(|start| start - self.line_offset)
            .unwrap_or(self.index);
        let open_start = self.index;
        self.bump_char();
        let open_span = self.span(open_start, self.index);
        let mut members = Vec::new();
        let mut closed = false;
        let mut stopped_at_barline = false;
        // Per-member slurs (`[(C(E] [C)E)]`, ABC 2.1 §4.11: "Both ties and
        // slurs may be used into, out of and between chords"). A `(` inside the
        // bracket opens a slur on the member that follows it; a `)` closes one on
        // the member that precedes it. Each binds to its own member (not the
        // chord head/tail), mirroring the per-member `tie` handling below.
        // `pending_member_starts` holds `(`s seen since the last member, to attach
        // to the next member; `deferred_slur_ends` holds a `)` with no preceding
        // member (malformed), re-emitted after the chord as a voice-level item.
        let mut pending_member_starts: Vec<SlurSyntax> = Vec::new();
        let mut deferred_slur_ends = Vec::new();
        let diagnostics_before = self.diagnostics.len();

        while let Some(ch) = self.peek_char() {
            match ch {
                ']' => {
                    self.bump_char();
                    closed = true;
                    break;
                }
                ch if ch.is_whitespace() => self.parse_whitespace(),
                '|' => {
                    // A chord can never span a bar line (ABC 2.1 §4.18: chords
                    // are note groups within a measure). An unclosed `[` would
                    // otherwise consume the following bar lines and discard the
                    // intervening measures. Stop the member scan at the bar
                    // line, leaving `self.index` AT the `|` so the caller's main
                    // loop re-reads it as a bar line. `closed` stays false, so
                    // the unclosed-chord recovery below preserves the partial
                    // `[...` run actually consumed.
                    stopped_at_barline = true;
                    break;
                }
                '^' | '_' | '=' => {
                    let Some(accidental) = self.parse_accidental_token() else {
                        continue;
                    };
                    if self.peek_char().is_some_and(is_note_letter) {
                        if let Some(note) = self.parse_note_syntax(Some(accidental)) {
                            let tie = self.parse_chord_member_tie();
                            members.push(ChordMemberSyntax {
                                span: note.span,
                                note,
                                tie,
                                slur_starts: std::mem::take(&mut pending_member_starts),
                                slur_ends: Vec::new(),
                            });
                        }
                    } else {
                        self.push_malformed(
                            accidental.span,
                            MalformedSyntaxKind::DanglingAccidental,
                            "abc.music.malformed_accidental",
                            "Accidentals must appear immediately before a chord member note",
                        );
                    }
                }
                'A'..='G' | 'a'..='g' => {
                    if let Some(note) = self.parse_note_syntax(None) {
                        let tie = self.parse_chord_member_tie();
                        members.push(ChordMemberSyntax {
                            span: note.span,
                            note,
                            tie,
                            slur_starts: std::mem::take(&mut pending_member_starts),
                            slur_ends: Vec::new(),
                        });
                    }
                }
                '-' => {
                    // A tie marker that is not directly after a member note
                    // (e.g. `[-CE]` or a doubled `--`). This is a misplaced or
                    // redundant marker: attach it to the most recent untied
                    // member if one exists, otherwise drop it — and always warn,
                    // since the strict parser never recovers silently.
                    if let Some(tie) = self.parse_chord_member_tie() {
                        self.diagnostics.push(redundant_chord_tie_warning(tie.span));
                        if let Some(last) = members.last_mut()
                            && last.tie.is_none()
                        {
                            last.tie = Some(tie);
                        }
                    }
                }
                '.' if self.starts_with(".-") => {
                    if let Some(tie) = self.parse_chord_member_tie() {
                        self.diagnostics.push(redundant_chord_tie_warning(tie.span));
                        if let Some(last) = members.last_mut()
                            && last.tie.is_none()
                        {
                            last.tie = Some(tie);
                        }
                    }
                }
                '.' if self.starts_with(".(") => {
                    pending_member_starts.push(self.parse_member_slur(SlurDirection::Start));
                }
                '.' if self.starts_with(".)") => {
                    let end = self.parse_member_slur(SlurDirection::End);
                    if let Some(last) = members.last_mut() {
                        last.slur_ends.push(end);
                    } else {
                        deferred_slur_ends.push(end);
                    }
                }
                '"' => self.parse_quoted_text(),
                '{' if self.nesting < MAX_NESTING => self.parse_grace_group(),
                '!' | '+' => self.parse_decoration(ch),
                '.' => self.parse_shorthand_decoration(),
                '~' | 'H' | 'L' | 'M' | 'O' | 'P' | 'S' | 'T' | 'u' | 'v' => {
                    self.parse_shorthand_decoration()
                }
                ch if self.is_user_symbol(ch) => self.parse_shorthand_decoration(),
                '(' if !self
                    .peek_next_char()
                    .is_some_and(|next| next.is_ascii_digit()) =>
                {
                    pending_member_starts.push(self.parse_member_slur(SlurDirection::Start));
                }
                ')' => {
                    let end = self.parse_member_slur(SlurDirection::End);
                    // `)` closes a slur on the member it follows; with no preceding
                    // member it is deferred to a voice-level item after the chord.
                    if let Some(last) = members.last_mut() {
                        last.slur_ends.push(end);
                    } else {
                        deferred_slur_ends.push(end);
                    }
                }
                _ => {
                    self.parse_malformed_single(
                        MalformedSyntaxKind::UnknownToken,
                        "abc.music.unknown_chord_token",
                        "Unknown chord-member token was preserved and skipped",
                    );
                }
            }
        }

        let close_span = closed.then(|| self.span(self.index - 1, self.index));
        if !closed {
            let span = self.span(start, self.index);
            self.push_token(MusicTokenKind::Malformed, span);
            self.push_malformed(
                span,
                MalformedSyntaxKind::UnclosedChord,
                "abc.music.unclosed_chord",
                "Chord group was preserved and skipped",
            );
            if recover_barline_members_as_notes && stopped_at_barline {
                for member in members {
                    for slur in member.slur_starts {
                        self.items.push(MusicItem::Slur(slur));
                    }
                    self.items.push(MusicItem::Note(member.note));
                    if let Some(tie) = member.tie {
                        self.items.push(MusicItem::Tie(tie));
                    }
                    for slur in member.slur_ends {
                        self.items.push(MusicItem::Slur(slur));
                    }
                }
                for slur in deferred_slur_ends {
                    self.items.push(MusicItem::Slur(slur));
                }
            }
            return;
        }

        // What stands after the last member has no note to bind to, and none outside
        // the brackets may take it.
        let trailing = self.take_pending_attachments();
        if let Some(from) = trailing.span_start() {
            let to = close_span.map_or(from, |close| close.start);
            self.diagnostics
                .push(trailing_chord_attachment_warning(Span::new(from, to)));
        }

        let length = self.parse_length_suffix();
        let end = length
            .as_ref()
            .map(|length| length.span.end - self.line_offset)
            .unwrap_or(self.index);
        let span = self.span(start, end);
        self.push_token(MusicTokenKind::Chord, span);
        // Say so when nothing inside the brackets has been reported already.
        if members.is_empty() && self.diagnostics.len() == diagnostics_before {
            self.diagnostics.push(empty_chord_warning(span));
        }
        self.items.push(MusicItem::Chord(ChordSyntax {
            span,
            attachments,
            open_span,
            close_span,
            members,
            length,
        }));
        for slur in deferred_slur_ends {
            self.items.push(MusicItem::Slur(slur));
        }
        // A `(` after the last member with no member to bind to (`[C(]`) opens a
        // slur on the FOLLOWING note, so re-emit it as a voice-level item.
        for slur in pending_member_starts {
            self.items.push(MusicItem::Slur(slur));
        }
    }

    /// Consume an optional tie marker (`-`) following a chord member note and
    /// return it as a [`TieSyntax`]. ABC 2.1 §4.11 allows ties on chord members
    /// (`[DA-]`). Returns `None` when the next character is not a tie.
    fn parse_chord_member_tie(&mut self) -> Option<TieSyntax> {
        let dotted = self.starts_with(".-");
        if !dotted && self.peek_char() != Some('-') {
            return None;
        }
        let start = self.index;
        if dotted {
            self.bump_char();
        }
        self.bump_char();
        let span = self.span(start, self.index);
        self.push_token(MusicTokenKind::Tie, span);
        Some(TieSyntax { span, dotted })
    }

    pub(super) fn parse_grace_group(&mut self) {
        // Attachments pending at `{` (quoted text, decorations) belong to the
        // MAIN note that follows the grace group (`"F"{AB}c` binds "F" to
        // `c`), so stash them while the inner elements parse — otherwise the
        // first grace note inside the braces would steal them.
        let stashed = std::mem::take(&mut self.pending_attachments);
        self.nesting += 1;
        let start = self.index;
        self.bump_char();
        let slash_span = if self.peek_char() == Some('/') {
            let slash_start = self.index;
            self.bump_char();
            Some(self.span(slash_start, self.index))
        } else {
            None
        };
        let mut elements = Vec::new();
        let mut closed = false;

        while let Some(ch) = self.peek_char() {
            match ch {
                '}' => {
                    self.bump_char();
                    closed = true;
                    break;
                }
                ch if ch.is_whitespace() => self.parse_whitespace(),
                '^' | '_' | '=' => {
                    let Some(accidental) = self.parse_accidental_token() else {
                        continue;
                    };
                    if self.peek_char().is_some_and(is_note_letter) {
                        if let Some(note) = self.parse_note_syntax(Some(accidental)) {
                            elements.push(GraceElementSyntax::Note(note));
                        }
                    } else {
                        let malformed = MalformedSyntax {
                            span: accidental.span,
                            kind: MalformedSyntaxKind::DanglingAccidental,
                        };
                        elements.push(GraceElementSyntax::Malformed(malformed.clone()));
                        self.push_malformed(
                            malformed.span,
                            malformed.kind,
                            "abc.music.malformed_accidental",
                            "Accidentals must appear immediately before a grace note",
                        );
                    }
                }
                'A'..='G' | 'a'..='g' => {
                    if let Some(note) = self.parse_note_syntax(None) {
                        elements.push(GraceElementSyntax::Note(note));
                    }
                }
                'z' => {
                    let rest = self.parse_rest_syntax(RestVisibility::Visible);
                    elements.push(GraceElementSyntax::Rest(rest));
                }
                'x' => {
                    let rest = self.parse_rest_syntax(RestVisibility::Invisible);
                    elements.push(GraceElementSyntax::Rest(rest));
                }
                '(' => {
                    let slur = self.parse_member_slur(SlurDirection::Start);
                    elements.push(GraceElementSyntax::Slur(slur));
                }
                ')' => {
                    let slur = self.parse_member_slur(SlurDirection::End);
                    elements.push(GraceElementSyntax::Slur(slur));
                }
                '[' => {
                    // The chord may bring along slurs that open or close just
                    // outside its members; they belong to the grace group too.
                    let first_item = self.items.len();
                    self.parse_chord(false);
                    for item in self.items.split_off(first_item) {
                        match item {
                            MusicItem::Chord(chord) => {
                                elements.push(GraceElementSyntax::Chord(chord));
                            }
                            MusicItem::Slur(slur) => {
                                elements.push(GraceElementSyntax::Slur(slur));
                            }
                            item => self.items.push(item),
                        }
                    }
                }
                '.' if self.starts_with(".(") => {
                    let slur = self.parse_member_slur(SlurDirection::Start);
                    elements.push(GraceElementSyntax::Slur(slur));
                }
                '.' if self.starts_with(".)") => {
                    let slur = self.parse_member_slur(SlurDirection::End);
                    elements.push(GraceElementSyntax::Slur(slur));
                }
                '"' => self.parse_quoted_text(),
                '!' | '+' => self.parse_decoration(ch),
                '.' => self.parse_shorthand_decoration(),
                '~' | 'H' | 'L' | 'M' | 'O' | 'P' | 'S' | 'T' | 'u' | 'v' => {
                    self.parse_shorthand_decoration()
                }
                ch if self.is_user_symbol(ch) => self.parse_shorthand_decoration(),
                _ => {
                    let start = self.index;
                    self.bump_char();
                    let malformed = MalformedSyntax {
                        span: self.span(start, self.index),
                        kind: MalformedSyntaxKind::UnknownToken,
                    };
                    elements.push(GraceElementSyntax::Malformed(malformed.clone()));
                    self.push_malformed(
                        malformed.span,
                        malformed.kind,
                        "abc.music.unknown_grace_token",
                        "Unknown grace-group token was preserved and skipped",
                    );
                }
            }
        }

        // Restore the caller's pending bundle, then re-append any leftover
        // inner pendings (e.g. trailing quoted text right before `}`) so they
        // bind to the next main note in source order.
        self.nesting -= 1;
        let inner_leftovers = std::mem::take(&mut self.pending_attachments);
        self.pending_attachments = stashed;
        self.pending_attachments.extend(inner_leftovers);

        let span = self.span(start, self.index);
        if closed {
            self.push_token(MusicTokenKind::GraceGroup, span);
            self.pending_attachments
                .grace_groups
                .push(GraceGroupSyntax {
                    span,
                    slash_span,
                    elements,
                });
        } else {
            self.push_token(MusicTokenKind::Malformed, span);
            self.push_malformed(
                span,
                MalformedSyntaxKind::UnclosedGraceGroup,
                "abc.music.unclosed_grace",
                "Grace group was preserved and skipped",
            );
        }
    }

    /// Consume a slur mark (`(`, `)` or its dotted `.(`, `.)` form) written inside
    /// a chord or grace group, for the caller to bind to a member.
    fn parse_member_slur(&mut self, direction: SlurDirection) -> SlurSyntax {
        let start = self.index;
        let dotted = self.peek_char() == Some('.');
        if dotted {
            self.bump_char();
        }
        self.bump_char();
        let span = self.span(start, self.index);
        self.push_token(MusicTokenKind::Slur, span);
        SlurSyntax {
            span,
            dotted,
            direction,
        }
    }

    pub(super) fn parse_note_syntax(
        &mut self,
        accidental: Option<AccidentalSyntax>,
    ) -> Option<NoteSyntax> {
        let attachments = self.take_pending_attachments();
        let core_start = accidental
            .as_ref()
            .map(|accidental| accidental.span.start - self.line_offset)
            .unwrap_or(self.index);
        let start = attachments
            .span_start()
            .map(|start| start - self.line_offset)
            .unwrap_or(core_start)
            .min(core_start);
        let pitch_start = self.index;
        let step = self.bump_char()?;
        let pitch_span = self.span(pitch_start, self.index);
        self.push_token(MusicTokenKind::Pitch, pitch_span);

        let octave_marks = self.parse_octave_marks();
        let length = self.parse_length_suffix();
        let end = length
            .as_ref()
            .map(|length| length.span.end - self.line_offset)
            .or_else(|| {
                octave_marks
                    .last()
                    .map(|mark| mark.span.end - self.line_offset)
            })
            .unwrap_or(self.index);
        Some(NoteSyntax {
            span: self.span(start, end),
            attachments,
            accidental,
            pitch: PitchSyntax {
                step,
                span: pitch_span,
            },
            octave_marks,
            length,
        })
    }

    pub(super) fn parse_rest_syntax(&mut self, visibility: RestVisibility) -> RestSyntax {
        let attachments = self.take_pending_attachments();
        let start = self.index;
        self.bump_char();
        let marker_span = self.span(start, self.index);
        self.push_token(MusicTokenKind::Rest, marker_span);
        let length = self.parse_length_suffix();
        let span = length
            .as_ref()
            .map(|length| {
                Span::new(
                    attachments.span_start().unwrap_or(marker_span.start),
                    length.span.end,
                )
            })
            .unwrap_or_else(|| {
                Span::new(
                    attachments.span_start().unwrap_or(marker_span.start),
                    marker_span.end,
                )
            });
        RestSyntax {
            span,
            attachments,
            visibility,
            marker_span,
            length,
        }
    }

    pub(super) fn parse_length_suffix(&mut self) -> Option<LengthSyntax> {
        let start = self.index;
        let numerator = self.parse_number_token();
        let mut slash_count = 0u8;
        let mut denominator = None;

        if self.peek_char() == Some('/') {
            while self.peek_char() == Some('/') {
                slash_count = slash_count.saturating_add(1);
                self.bump_char();
            }
            denominator = self.parse_number_token();
        }

        if numerator.is_none() && slash_count == 0 {
            return None;
        }

        let end = self.index;
        let span = self.span(start, end);
        self.push_token(MusicTokenKind::Length, span);
        let numerator_value = numerator.map(|number| number.value).unwrap_or(1);
        let denominator_value = match (slash_count, denominator) {
            (0, _) => 1,
            (_, Some(number)) if number.value == 0 => {
                self.diagnostics.push(invalid_length_warning(
                    number.span,
                    "Length denominator cannot be zero; recovered as denominator 1",
                ));
                1
            }
            (slashes, Some(number)) => {
                if slashes > 1 {
                    self.diagnostics.push(invalid_length_warning(
                        span,
                        "Extra slashes before a length denominator were ignored",
                    ));
                }
                number.value
            }
            (slashes, None) => slash_denominator(slashes).unwrap_or_else(|| {
                self.diagnostics.push(invalid_length_warning(
                    span,
                    "Length slash shorthand is too long; recovered as denominator 1",
                ));
                1
            }),
        };
        let numerator_value = if let Some(number) = numerator
            && number.value == 0
        {
            self.diagnostics.push(invalid_length_warning(
                number.span,
                "Length numerator cannot be zero; recovered as numerator 1",
            ));
            1
        } else {
            numerator_value
        };

        Some(LengthSyntax {
            span,
            raw: self.text[start..end].to_owned(),
            numerator,
            slash_count,
            denominator,
            multiplier: Fraction::new(numerator_value, denominator_value),
        })
    }

    pub(super) fn parse_number_token(&mut self) -> Option<SpannedNumber> {
        let start = self.index;
        while self.peek_char().is_some_and(|ch| ch.is_ascii_digit()) {
            self.bump_char();
        }
        if start == self.index {
            return None;
        }
        let span = self.span(start, self.index);
        let raw = &self.text[start..self.index];
        let value = raw.parse().unwrap_or_else(|_| {
            self.diagnostics.push(invalid_length_warning(
                span,
                "Number is too large; recovered as 1",
            ));
            1
        });
        Some(SpannedNumber { value, span })
    }

    pub(super) fn parse_broken_rhythm(&mut self) {
        let start = self.index;
        let Some(marker) = self.bump_char() else {
            return;
        };
        while self.peek_char() == Some(marker) {
            self.bump_char();
        }
        let span = self.span(start, self.index);
        self.push_token(MusicTokenKind::BrokenRhythm, span);
        self.items.push(MusicItem::BrokenRhythm(BrokenRhythmSyntax {
            span,
            direction: if marker == '<' {
                BrokenRhythmDirection::LeftShorter
            } else {
                BrokenRhythmDirection::RightShorter
            },
            count: u8::try_from(self.index - start).unwrap_or(u8::MAX),
        }));
    }

    pub(super) fn parse_tuplet(&mut self) {
        // A tuplet marker precedes its first note, so pending attachments
        // ride across it and bind to that note (`"F"(3CDE` binds "F" to `C`).
        let start = self.index;
        self.bump_char();
        let Some(p) = self.parse_number_token() else {
            let span = self.span(start, self.index);
            self.push_token(MusicTokenKind::Malformed, span);
            self.push_malformed(
                span,
                MalformedSyntaxKind::InvalidTuplet,
                "abc.music.invalid_tuplet",
                "Tuplet specifier must start with a number",
            );
            return;
        };

        let mut q = None;
        let mut r = None;
        if self.peek_char() == Some(':') {
            self.bump_char();
            q = self.parse_number_token();
            if self.peek_char() == Some(':') {
                self.bump_char();
                r = self.parse_number_token();
            }
        }

        let span = self.span(start, self.index);
        self.push_token(MusicTokenKind::Tuplet, span);
        if !(2..=9).contains(&p.value) {
            self.diagnostics.push(invalid_tuplet_warning(span));
        }
        self.items
            .push(MusicItem::Tuplet(TupletSyntax { span, p, q, r }));
    }
}

fn slash_denominator(slash_count: u8) -> Option<u32> {
    1u32.checked_shl(u32::from(slash_count))
}
