use super::kept_captures::KeptCaptures;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeldUntil {
    Dropped,
    ItemsRead,
}

impl HeldUntil {
    pub fn outlasts(self, kept: KeptCaptures) -> bool {
        self == Self::Dropped || kept != KeptCaptures::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::HeldUntil;
    use crate::ownership::loans::kept_captures::KeptCaptures;

    #[test]
    fn only_a_result_that_keeps_no_capture_ends_what_is_held_until_the_items_are_read() {
        let read = HeldUntil::ItemsRead;
        assert!(read.outlasts(KeptCaptures::All));
        assert!(read.outlasts(KeptCaptures::ResultCaptures));
        assert!(!read.outlasts(KeptCaptures::Nothing));
        assert!(HeldUntil::Dropped.outlasts(KeptCaptures::Nothing));
    }
}
