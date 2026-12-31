#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum ExpectedOrigin {
    Signature,
    CalleeParameter,
    EarlierRound,
    Surroundings,
}

impl ExpectedOrigin {
    pub(in crate::types) fn is_an_earlier_round(self) -> bool {
        self == Self::EarlierRound
    }

    pub(in crate::types) fn of_result(self) -> Self {
        match self {
            Self::Signature | Self::EarlierRound => self,
            Self::CalleeParameter | Self::Surroundings => Self::Surroundings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ExpectedOrigin;

    #[test]
    fn only_a_signature_and_an_earlier_round_pass_their_origin_to_their_result() {
        let origins = [
            ExpectedOrigin::Signature,
            ExpectedOrigin::EarlierRound,
            ExpectedOrigin::CalleeParameter,
            ExpectedOrigin::Surroundings,
        ]
        .map(ExpectedOrigin::of_result);
        assert_eq!(
            origins,
            [
                ExpectedOrigin::Signature,
                ExpectedOrigin::EarlierRound,
                ExpectedOrigin::Surroundings,
                ExpectedOrigin::Surroundings
            ]
        );
    }
}
