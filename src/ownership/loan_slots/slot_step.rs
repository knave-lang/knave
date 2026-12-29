#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotStep {
    Referent,
    Unnamed,
    Argument(usize),
    Lifetime(usize),
}

impl SlotStep {
    pub const BITS: u32 = 5;
    pub const REFERENT: u64 = 0;
    const UNNAMED: u64 = 1;
    pub const FIRST_ARGUMENT: u64 = 2;
    const FIRST_LIFETIME: u64 = 17;
    const INDEXES: u64 = 15;

    pub fn code(self) -> Option<u64> {
        match self {
            Self::Referent => Some(Self::REFERENT),
            Self::Unnamed => Some(Self::UNNAMED),
            Self::Argument(index) => Self::indexed(Self::FIRST_ARGUMENT, index),
            Self::Lifetime(index) => Self::indexed(Self::FIRST_LIFETIME, index),
        }
    }

    fn indexed(first: u64, index: usize) -> Option<u64> {
        let index = u64::try_from(index).ok()?;
        (index < Self::INDEXES).then_some(first + index)
    }
}

#[cfg(test)]
mod tests {
    use super::SlotStep;

    #[test]
    fn every_step_with_a_code_has_its_own_and_fits_its_bits() {
        let mut codes: Vec<u64> = [SlotStep::Referent, SlotStep::Unnamed]
            .into_iter()
            .chain((0..20).map(SlotStep::Argument))
            .chain((0..20).map(SlotStep::Lifetime))
            .filter_map(SlotStep::code)
            .collect();
        let coded = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!((coded, codes.len()), (32, 32));
        assert!(codes.iter().all(|code| code >> SlotStep::BITS == 0));
    }
}
