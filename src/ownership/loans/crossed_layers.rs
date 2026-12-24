use super::holdings::Holdings;
use crate::types::Type;

#[derive(Clone, Copy, Default)]
pub struct CrossedLayers {
    count: usize,
}

impl CrossedLayers {
    pub fn of(ty: &Type) -> Self {
        Self::from(ty.depth_of_references_and_muts())
    }

    pub fn by_reading(reference: &Type, value: &Type) -> Self {
        let read = reference.depth_of_references_and_muts();
        Self::from(read.saturating_sub(value.depth_of_references_and_muts()))
    }

    pub fn dropped_from(self, held: Holdings) -> Holdings {
        (0..self.count).fold(held, |held, _| held.referent())
    }
}

impl From<usize> for CrossedLayers {
    fn from(count: usize) -> Self {
        Self { count }
    }
}

#[cfg(test)]
mod tests {
    use super::CrossedLayers;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::types::Type;

    #[test]
    fn each_crossed_reference_drops_the_loan_it_holds() {
        let shared_behind_a_mut = CrossedLayers::of(&Type::mutable(Type::shared(Type::unit())));
        let inner = Holdings::from(HeldValue::of(BindingId::from_index(1)));
        let held = (inner.clone().within())
            .merged(Holdings::from(LoanId::new(1)))
            .within()
            .merged(Holdings::from(LoanId::new(2)));
        let left = shared_behind_a_mut.dropped_from(held);
        assert_eq!(left.loans().count(), 0);
        assert_eq!(left, inner);
    }

    #[test]
    fn a_reference_to_a_reference_crosses_two_layers() {
        let twice = CrossedLayers::of(&Type::shared(Type::shared(Type::unit())));
        let held = Holdings::from(LoanId::new(1))
            .within()
            .merged(Holdings::from(LoanId::new(2)));
        assert_eq!(twice.dropped_from(held), Holdings::default());
    }

    #[test]
    fn a_value_behind_no_reference_keeps_what_it_holds() {
        let held = Holdings::from(LoanId::new(1));
        assert_eq!(
            CrossedLayers::of(&Type::unit()).dropped_from(held.clone()),
            held
        );
    }
}
