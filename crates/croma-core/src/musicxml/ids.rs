//! The `xs:ID` values of the document: valid XML names, each used once.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::Score;

pub(crate) struct XmlIds {
    parts: Vec<PartIds>,
}

struct PartIds {
    id: String,
    /// The written id of each of the part's instruments, in their order.
    instruments: Vec<String>,
    /// The written id for each instrument id the notes use.
    by_model_id: BTreeMap<String, String>,
}

impl XmlIds {
    pub(crate) fn new(score: &Score) -> Self {
        let mut used = BTreeSet::new();
        // Parts first: an instrument gives way to a part of the same id.
        let ids: Vec<String> = score
            .parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let fallback = format!("P{}", index + 1);
                let id = part.id.value.trim();
                let id = if id.is_empty() { fallback.as_str() } else { id };
                unique(xml_name(id), &mut used)
            })
            .collect();
        let parts = score
            .parts
            .iter()
            .zip(ids)
            .map(|(part, id)| {
                let mut by_model_id = BTreeMap::new();
                let instruments = if part.instruments.is_empty() {
                    (1..=part.voices.len())
                        .map(|number| unique(format!("{id}-I{number}"), &mut used))
                        .collect()
                } else {
                    part.instruments
                        .iter()
                        .map(|instrument| {
                            let written = unique(xml_name(instrument.id.trim()), &mut used);
                            by_model_id
                                .entry(instrument.id.trim().to_owned())
                                .or_insert_with(|| written.clone());
                            written
                        })
                        .collect()
                };
                PartIds {
                    id,
                    instruments,
                    by_model_id,
                }
            })
            .collect();
        Self { parts }
    }

    pub(crate) fn part(&self, part_index: usize) -> &str {
        &self.parts[part_index].id
    }

    /// The id of the part's instrument at `position`.
    pub(crate) fn instrument(&self, part_index: usize, position: usize) -> &str {
        &self.parts[part_index].instruments[position]
    }

    /// The written id of the instrument that a note of the part names, or `None`
    /// when the part has no such instrument.
    pub(crate) fn note_instrument(&self, part_index: usize, model_id: &str) -> Option<&str> {
        self.parts[part_index]
            .by_model_id
            .get(model_id.trim())
            .map(String::as_str)
    }
}

/// `raw` with every character that an XML name cannot have replaced.
fn xml_name(raw: &str) -> String {
    let mut name = raw
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
                ch
            } else {
                '_'
            }
        })
        .collect::<String>();
    if name
        .chars()
        .next()
        .is_none_or(|ch| !ch.is_ascii_alphabetic() && ch != '_')
    {
        name.insert(0, 'P');
    }
    name
}

/// `id`, with a number added when the document already has it.
fn unique(id: String, used: &mut BTreeSet<String>) -> String {
    let mut candidate = id.clone();
    let mut number = 2u32;
    while !used.insert(candidate.clone()) {
        candidate = format!("{id}_{number}");
        number += 1;
    }
    candidate
}
