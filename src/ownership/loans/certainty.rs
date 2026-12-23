use std::ops::BitAnd;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Certainty {
    Certain,
    Possible,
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
    }
}
