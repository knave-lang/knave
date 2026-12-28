use std::fmt;

use crate::core::ModulePath;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedName<'t> {
    module: &'t str,
    name: &'t str,
}

impl<'t> PlacedName<'t> {
    pub(super) const OPENING_NONCHARACTER: char = '\u{FDD0}';
    const DIVIDING_NONCHARACTER: char = '\u{FDD1}';
    const CLOSING_NONCHARACTER: char = '\u{FDD2}';

    pub fn new(module: &'t ModulePath, name: &'t str) -> Self {
        Self {
            module: module.as_str(),
            name,
        }
    }

    pub fn has_mark(text: &str) -> bool {
        text.contains([
            Self::OPENING_NONCHARACTER,
            Self::DIVIDING_NONCHARACTER,
            Self::CLOSING_NONCHARACTER,
        ])
    }

    pub(super) fn is_in(text: &str) -> bool {
        !text.is_ascii() && text.contains(Self::OPENING_NONCHARACTER)
    }

    pub(super) fn leading(opened: &'t str) -> Option<(Self, &'t str)> {
        let (placed, rest) = opened.split_once(Self::CLOSING_NONCHARACTER)?;
        let (module, name) = placed.split_once(Self::DIVIDING_NONCHARACTER)?;
        Some((Self { module, name }, rest))
    }

    pub(super) fn is_namesake_of(&self, other: &Self) -> bool {
        self.name == other.name && self.module != other.module
    }

    pub(super) fn bare(&self) -> &'t str {
        self.name
    }

    pub(super) fn with_module(&self) -> String {
        ModulePath::joined(&[self.module, self.name])
    }
}

impl fmt::Display for PlacedName<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}{}{}{}{}",
            Self::OPENING_NONCHARACTER,
            self.module,
            Self::DIVIDING_NONCHARACTER,
            self.name,
            Self::CLOSING_NONCHARACTER
        )
    }
}

#[cfg(test)]
mod tests {
    use super::PlacedName;

    #[test]
    fn a_text_with_any_one_mark_has_a_mark() {
        let marks = [
            PlacedName::OPENING_NONCHARACTER,
            PlacedName::DIVIDING_NONCHARACTER,
            PlacedName::CLOSING_NONCHARACTER,
        ];
        for mark in marks {
            assert!(PlacedName::has_mark(&format!("map{mark}point")), "{mark:?}");
        }
    }

    #[test]
    fn a_text_without_marks_has_none() {
        assert!(!PlacedName::has_mark("expected `map/point`, found `é`"));
    }
}
