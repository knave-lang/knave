#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum ExpectedOrigin {
    Signature,
    CalleeParameter,
    Surroundings,
}

impl ExpectedOrigin {
    pub(in crate::types) fn of_result(self) -> Self {
        match self {
            Self::Signature => Self::Signature,
            Self::CalleeParameter | Self::Surroundings => Self::Surroundings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ExpectedOrigin;

    #[test]
    fn only_a_signature_passes_its_origin_to_its_result() {
        let origins = [
            ExpectedOrigin::Signature,
            ExpectedOrigin::CalleeParameter,
            ExpectedOrigin::Surroundings,
        ]
        .map(ExpectedOrigin::of_result);
        assert_eq!(
            origins,
            [
                ExpectedOrigin::Signature,
                ExpectedOrigin::Surroundings,
                ExpectedOrigin::Surroundings
            ]
        );
    }
}
