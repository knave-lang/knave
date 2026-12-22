#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeptCaptures {
    All,
    ResultCaptures,
    Nothing,
}

impl KeptCaptures {
    pub fn narrowed(self, to: Self) -> Self {
        match (self, to) {
            (Self::Nothing, _) | (_, Self::Nothing) => Self::Nothing,
            (Self::ResultCaptures, _) | (_, Self::ResultCaptures) => Self::ResultCaptures,
            (Self::All, Self::All) => Self::All,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::KeptCaptures;

    #[test]
    fn narrowing_keeps_the_fewer_captures_of_the_two() {
        let all = KeptCaptures::All;
        let kept = KeptCaptures::ResultCaptures;
        let nothing = KeptCaptures::Nothing;
        assert_eq!(all.narrowed(all), all);
        assert_eq!(all.narrowed(kept), kept);
        assert_eq!(kept.narrowed(all), kept);
        assert_eq!(kept.narrowed(nothing), nothing);
        assert_eq!(nothing.narrowed(kept), nothing);
    }
}
