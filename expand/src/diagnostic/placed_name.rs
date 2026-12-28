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
