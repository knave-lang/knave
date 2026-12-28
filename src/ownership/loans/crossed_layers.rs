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

    pub fn onto_the_innermost_shared_borrow(ty: &Type) -> Option<Self> {
        let (Type::Ref(_, inner) | Type::Mut(_, inner)) = ty else {
            return None;
        };
        if inner.is_reference() {
            let beneath = Self::onto_the_innermost_shared_borrow(inner)?;
            return Some(Self::from(beneath.count + 1));
        }
        matches!(ty, Type::Ref(..)).then(Self::default)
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

    #[test]
    fn a_coercion_crosses_each_layer_around_the_innermost_shared_borrow() {
        let crossed = |ty: Type| {
            CrossedLayers::onto_the_innermost_shared_borrow(&ty).map(|layers| layers.count)
        };
        let shared = Type::shared(Type::unit());
        assert_eq!(crossed(shared.clone()), Some(0));
        assert_eq!(crossed(Type::shared(shared.clone())), Some(1));
        assert_eq!(crossed(Type::mutable(Type::shared(shared))), Some(2));
        assert_eq!(crossed(Type::shared(Type::mutable(Type::unit()))), None);
        assert_eq!(crossed(Type::unit()), None);
    }
}
