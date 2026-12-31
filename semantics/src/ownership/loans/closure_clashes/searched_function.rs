use std::cell::OnceCell;

use super::lent_places::LentPlaces;
use super::plain_forms::PlainForms;
use super::straight_path::StraightPath;
use crate::core::BindingId;
use crate::ownership::whole_value_changes::WholeValueChanges;
use crate::types::{TypedBinder, TypedExpr, TypedLambda, TypedProgram};

pub struct SearchedFunction<'s, 'p> {
    pub program: &'p TypedProgram,
    pub places: &'s LentPlaces<'p>,
    pub forms: &'s PlainForms<'s, 'p>,
    pub binding: BindingId,
    pub lambda: &'p TypedLambda,
    pub path: StraightPath<'p>,
    locals: OnceCell<Vec<(&'p TypedBinder, &'p TypedExpr)>>,
}

impl<'s, 'p> SearchedFunction<'s, 'p> {
    pub fn new(
        program: &'p TypedProgram,
        (places, forms): (&'s LentPlaces<'p>, &'s PlainForms<'s, 'p>),
        (binding, lambda): (BindingId, &'p TypedLambda),
    ) -> Self {
        Self {
            program,
            places,
            forms,
            binding,
            lambda,
            path: StraightPath::through_block(&lambda.body),
            locals: OnceCell::new(),
        }
    }

    pub fn name(&self, local: BindingId) -> &'p str {
        self.program.bindings.get(local).name()
    }

    pub fn closure_named(&self, local: BindingId) -> Option<&'p TypedLambda> {
        let (_, closure) = self.named().find(|(name, _)| *name == local)?;
        (!self.gives_a_new_closure_to(local)).then_some(closure)
    }

    pub fn gives_a_new_closure_to(&self, local: BindingId) -> bool {
        WholeValueChanges::site(self.lambda, local).is_some()
    }

    pub fn named(&self) -> impl Iterator<Item = (BindingId, &'p TypedLambda)> {
        (self.locals().iter())
            .filter_map(|(binder, value)| Some((binder.binding, value.lambda_value()?)))
    }

    pub fn binders(&self) -> Vec<&'p TypedBinder> {
        (self.locals().iter().map(|(binder, _)| *binder))
            .chain(&self.lambda.params)
            .collect()
    }

    fn locals(&self) -> &[(&'p TypedBinder, &'p TypedExpr)] {
        (self.locals).get_or_init(|| self.lambda.body.let_bindings().collect())
    }
}
