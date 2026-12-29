use std::collections::BTreeSet;

use super::identifier::Identifier;
use super::runtime::PartNames;
use super::runtime_part::RuntimePart;

pub struct EmittedCode<'a> {
    text: &'a str,
}

impl<'a> EmittedCode<'a> {
    pub const RUNTIME_MODULE: &'static str = "rt";
    pub const RUNTIME_PATH: &'static str = "crate::rt::";

    pub fn new(text: &'a str) -> Self {
        Self { text }
    }

    pub fn named_parts(&self) -> BTreeSet<RuntimePart> {
        self.text
            .match_indices(Self::RUNTIME_PATH)
            .filter_map(|(start, path)| PartNames::part_of(self.identifier_at(start + path.len())))
            .collect()
    }

    fn identifier_at(&self, start: usize) -> &'a str {
        let rest = &self.text[start..];
        &rest[..Identifier::leading_length(rest.as_bytes())]
    }

    pub fn contains(&self, marker: &str) -> bool {
        self.text.contains(marker)
    }

    pub fn contains_unprefixed(&self, marker: &str) -> bool {
        self.text
            .match_indices(marker)
            .any(|(start, _)| !self.continues_identifier(start))
    }

    fn continues_identifier(&self, start: usize) -> bool {
        self.text.as_bytes()[..start]
            .last()
            .copied()
            .is_some_and(Identifier::is_part)
    }
}
