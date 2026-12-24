use std::ops::BitAnd;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Certainty {
    Certain,
    Possible,
    InOneOfSeveralParts,
}

impl Certainty {
    pub const EVERY: [Self; 3] = [Self::Certain, Self::Possible, Self::InOneOfSeveralParts];
}

impl BitAnd for Certainty {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        self.max(other)
    }
}

#[cfg(test)]
mod tests {
    use super::Certainty;

    #[test]
    fn a_possible_step_makes_every_later_step_possible() {
        let certain = Certainty::Certain;
        let possible = Certainty::Possible;
        assert_eq!(certain & certain, certain);
        assert_eq!(certain & possible, possible);
        assert_eq!(possible & certain, possible);
        let in_a_part = Certainty::InOneOfSeveralParts;
        assert_eq!(possible & in_a_part, in_a_part);
    }
}
