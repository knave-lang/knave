use super::held_value::HeldValue;
use super::loan_depth::LoanDepth;
use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorrowOrigin {
    Lent(BindingId, LoanDepth),
    Held(HeldValue),
}

impl BorrowOrigin {
    pub fn referent(self) -> Option<Self> {
        match self {
            Self::Lent(root, layer) => layer.shifted(-1).map(|layer| Self::Lent(root, layer)),
            Self::Held(value) => Some(Self::Held(value.moved_to(value.placement().referent()))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BorrowOrigin;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::loan_depth::LoanDepth;

    #[test]
    fn the_referent_of_a_lent_place_loses_the_top_layer_and_raises_the_next() {
        let root = BindingId::from_index(1);
        assert_eq!(BorrowOrigin::Lent(root, LoanDepth::TOP).referent(), None);
        assert_eq!(
            BorrowOrigin::Lent(root, LoanDepth::at(1)).referent(),
            Some(BorrowOrigin::Lent(root, LoanDepth::TOP))
        );
    }

    #[test]
    fn the_referent_of_a_held_value_places_its_layers_one_higher() {
        let value = HeldValue::of(BindingId::from_index(1));
        let referent = value.moved_to(value.placement().referent());
        assert_eq!(
            BorrowOrigin::Held(value).referent(),
            Some(BorrowOrigin::Held(referent))
        );
    }
}
