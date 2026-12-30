use super::lent_places::LentPlaces;
use super::plain_forms::PlainForms;
use super::straight_path::StraightPath;
use crate::core::BindingId;
use crate::types::{TypedBinder, TypedLambda, TypedProgram};

pub struct SearchedFunction<'s, 'p> {
    pub program: &'p TypedProgram,
    pub places: &'s LentPlaces<'p>,
    pub forms: &'s PlainForms<'s, 'p>,
    pub binding: BindingId,
    pub lambda: &'p TypedLambda,
    pub path: StraightPath<'p>,
    pub binders: Vec<&'p TypedBinder>,
    pub named: Vec<(BindingId, &'p TypedLambda)>,
}

impl<'s, 'p> SearchedFunction<'s, 'p> {
    pub fn name(&self, local: BindingId) -> &'p str {
        self.program.bindings.get(local).name()
    }

    pub fn closure_named(&self, local: BindingId) -> Option<&'p TypedLambda> {
        let (_, closure) = self.named.iter().find(|(name, _)| *name == local)?;
        Some(closure)
    }
}
