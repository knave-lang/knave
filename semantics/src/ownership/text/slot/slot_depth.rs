use super::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::type_path::PathParts;

pub struct SlotDepth<'s>(&'s Slot);

impl<'s> SlotDepth<'s> {
    pub fn of(slot: &'s Slot) -> Self {
        Self(slot)
    }

    pub fn is_inside_a_value(&self) -> bool {
        let path = PathParts::of(&self.0.path);
        match self.0.owner {
            SlotOwner::TraitMethod(_) => !path.are_one_step(),
            _ => !self.0.is_whole(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SlotDepth;
    use crate::core::BindingId;
    use crate::ownership::text::slot::Slot;
    use crate::ownership::text::slot_owner::SlotOwner;
    use crate::ownership::text::type_path::TypePath;

    #[test]
    fn a_parameter_of_a_trait_method_is_whole_and_its_elements_are_inside() {
        let method = SlotOwner::TraitMethod(BindingId::from_index(0));
        let parameter = TypePath::default().child(1);
        let element = Slot::new(method.clone(), parameter.child(0));
        assert!(!SlotDepth::of(&Slot::new(method, parameter)).is_inside_a_value());
        assert!(SlotDepth::of(&element).is_inside_a_value());
    }
}
