use super::representation::Representation;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    Owned,
    Lendable,
    View,
    Generic,
    Lent,
    OwnedOrMixed,
    Given,
}

impl Need {
    pub fn written(text: Representation) -> Option<Self> {
        match text {
            Representation::Owned => Some(Self::Owned),
            Representation::View => Some(Self::View),
            Representation::Lent => Some(Self::Lent),
            _ => None,
        }
    }

    pub fn stronger(self, other: Self) -> Self {
        match (self, other) {
            (Self::Lent, Self::Lendable) | (Self::Lendable, Self::Lent) => Self::Lent,
            _ => self.min(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Need;

    #[test]
    fn an_owned_need_outranks_a_view() {
        assert_eq!(Need::View.stronger(Need::Owned), Need::Owned);
    }

    #[test]
    fn written_lent_text_outranks_a_place_that_can_lend() {
        assert_eq!(Need::Lendable.stronger(Need::Lent), Need::Lent);
        assert_eq!(Need::Lent.stronger(Need::Lendable), Need::Lent);
    }

    #[test]
    fn a_view_outranks_owned_or_mixed_text() {
        assert_eq!(Need::OwnedOrMixed.stronger(Need::View), Need::View);
    }
}
