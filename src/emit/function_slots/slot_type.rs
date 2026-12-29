use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotType {
    Unknown,
    Named(BindingId),
    TakesFunction(BindingId),
    TakeFunctions,
    Unnamed(usize),
    LendingClosure(usize),
    Pointer,
    ReadByRust,
    Captured,
    Returned(BindingId),
}

impl SlotType {
    pub(super) fn joined(self, other: Self) -> Self {
        match (self, other) {
            _ if self == other => self,
            (Self::Unknown, _) => other,
            (_, Self::Unknown) => self,
            (Self::ReadByRust, _) => other,
            (_, Self::ReadByRust) => self,
            (Self::Captured | Self::Returned(_), _) | (_, Self::Captured | Self::Returned(_)) => {
                Self::Captured
            }
            _ => self.pointer_shared_with(other),
        }
    }

    fn pointer_shared_with(self, other: Self) -> Self {
        match (self, other) {
            (Self::TakesFunction(_), Self::TakesFunction(_) | Self::TakeFunctions)
            | (Self::TakeFunctions, _) => Self::TakeFunctions,
            (Self::TakesFunction(_), _) => self,
            (_, Self::TakesFunction(_) | Self::TakeFunctions) => other,
            _ => Self::Pointer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SlotType;
    use crate::core::BindingId;

    struct EveryKind;

    impl EveryKind {
        fn all() -> Vec<SlotType> {
            let [first, second] = [1, 2].map(BindingId::from_index);
            vec![
                SlotType::Unknown,
                SlotType::Named(first),
                SlotType::Named(second),
                SlotType::TakesFunction(first),
                SlotType::TakesFunction(second),
                SlotType::TakeFunctions,
                SlotType::Unnamed(1),
                SlotType::Unnamed(2),
                SlotType::LendingClosure(1),
                SlotType::LendingClosure(2),
                SlotType::Pointer,
                SlotType::ReadByRust,
                SlotType::Captured,
                SlotType::Returned(first),
                SlotType::Returned(second),
            ]
        }
    }

    #[test]
    fn the_join_of_a_pair_does_not_depend_on_the_order() {
        for left in EveryKind::all() {
            assert!(left.joined(left) == left);
            for right in EveryKind::all() {
                assert!(left.joined(right) == right.joined(left));
            }
        }
    }

    #[test]
    fn the_join_of_a_triple_does_not_depend_on_the_grouping() {
        for left in EveryKind::all() {
            for middle in EveryKind::all() {
                for right in EveryKind::all() {
                    let from_the_left = left.joined(middle).joined(right);
                    let from_the_right = left.joined(middle.joined(right));
                    assert!(from_the_left == from_the_right);
                }
            }
        }
    }

    #[test]
    fn a_read_by_rust_raises_nothing() {
        for kind in EveryKind::all() {
            let after_a_read = SlotType::ReadByRust.joined(kind);
            let known = kind != SlotType::Unknown;
            assert!(after_a_read == if known { kind } else { SlotType::ReadByRust });
        }
    }

    #[test]
    fn two_functions_that_take_a_function_join_to_a_value_that_names_neither() {
        let [first, second] = [1, 2]
            .map(BindingId::from_index)
            .map(SlotType::TakesFunction);
        assert!(first.joined(second) == SlotType::TakeFunctions);
    }
}
