#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PatternBars {
    Ordinary,
    Leading,
    LeadingThenAlternative,
}

impl PatternBars {
    pub fn after_an_alternative(self) -> Self {
        match self {
            Self::Leading => Self::LeadingThenAlternative,
            _ => self,
        }
    }

    pub fn after_a_bar_in_brackets(self) -> Self {
        match self {
            Self::Leading => Self::Ordinary,
            _ => self,
        }
    }
}
