use crate::types::{Pipelines, Type};

#[derive(Clone, Copy)]
pub struct IteratedItems<'p> {
    pipelines: Pipelines<'p>,
}

impl<'p> IteratedItems<'p> {
    pub fn new(pipelines: Pipelines<'p>) -> Self {
        Self { pipelines }
    }

    pub fn exist_in(&self, ty: &Type) -> bool {
        self.pipelines.holds_an_iterator(ty)
    }

    pub fn borrow_from_the_source(&self, ty: &Type) -> bool {
        match ty {
            Type::Named(_, items) if self.pipelines.is_pipeline(ty) => {
                items.iter().all(Self::is_a_lent_element)
            }
            Type::Named(_, arguments) => arguments
                .iter()
                .all(|argument| self.borrow_from_the_source(argument)),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.borrow_from_the_source(inner),
            _ => true,
        }
    }

    fn is_a_lent_element(item: &Type) -> bool {
        matches!(item, Type::Ref(_, element) if !element.is_held_as_view())
    }
}
