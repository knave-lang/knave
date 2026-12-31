use crate::ownership::text::callee_scheme::CalleeScheme;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_position::TextPositions;
use crate::ownership::text::text_program::site::Site;
use crate::ownership::text::text_traits::TextTraits;
use crate::types::{GenericBinding, GenericId, Type};

pub struct UnreadElements<'s, 'p> {
    scheme: &'s CalleeScheme<'p>,
    traits: TextTraits<'s>,
}

impl<'s, 'p> UnreadElements<'s, 'p> {
    pub fn new(scheme: &'s CalleeScheme<'p>, traits: TextTraits<'s>) -> Self {
        Self { scheme, traits }
    }

    pub fn slots(&self, (call, callee): (Site, &Type), result: &Type) -> Vec<Slot> {
        GenericBinding::of(self.scheme.declared(), callee)
            .into_bound()
            .into_iter()
            .filter(|(generic, held)| {
                !result.mentions(*generic) && self.takes_any_element(*generic, held)
            })
            .flat_map(|(generic, held)| Self::elements(&SlotOwner::Variable(call, generic), &held))
            .collect()
    }

    fn takes_any_element(&self, generic: GenericId, held: &Type) -> bool {
        let opaque = Self::with_opaque_elements(held, &Type::Generic(generic));
        (self.scheme.bounds().of(generic).into_iter())
            .all(|bound| self.traits.hold_for_every(bound, &opaque))
    }

    fn with_opaque_elements(held: &Type, element: &Type) -> Type {
        held.map_parts(|part| {
            if TextPositions::holds_top_text(part) {
                element.clone()
            } else {
                Self::with_opaque_elements(part, element)
            }
        })
    }

    fn elements(owner: &SlotOwner, held: &Type) -> Vec<Slot> {
        (TextPositions::of(held).into_iter())
            .filter(|position| !position.path.is_top())
            .map(|position| Slot::new(owner.clone(), position.path))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::UnreadElements;
    use crate::core::BindingId;
    use crate::types::{GenericId, Type};

    #[test]
    fn each_text_element_becomes_opaque() {
        let element = Type::Generic(GenericId::new(0));
        let holding = |held: Type| {
            let row = Type::Named(BindingId::from_index(0), vec![held]);
            Type::Named(BindingId::from_index(1), vec![row, Type::unit()])
        };
        assert_eq!(
            UnreadElements::with_opaque_elements(&holding(Type::str_ref()), &element),
            holding(element)
        );
    }
}
