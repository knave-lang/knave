use super::searched_function::SearchedFunction;
use crate::ownership::loans::lending::Lending;
use crate::source::Span;
use crate::types::{ChangedRoot, PassedCall, TypedExpr, TypedLambda};

pub struct ChangedPlaces<'s, 'p>(pub &'s SearchedFunction<'s, 'p>);

impl<'p> ChangedPlaces<'_, 'p> {
    pub fn lent_to(&self, closure: &'p TypedLambda) -> Vec<Lending> {
        let mut lent = self.0.places.changed_by(closure);
        if !lent.is_empty() {
            let changed: Vec<_> = (closure.body.expressions())
                .flat_map(|value| self.changed_in(value))
                .collect();
            lent.retain(|lent| changed.contains(&lent.lent().span()));
        }
        lent
    }

    fn changed_in(&self, value: &TypedExpr) -> Vec<Span> {
        (value.children().into_iter())
            .flat_map(|part| self.changed_in(part))
            .chain(self.changed_at(value))
            .collect()
    }

    fn changed_at(&self, value: &TypedExpr) -> Vec<Span> {
        let Some(call) = PassedCall::of(value) else {
            return Vec::new();
        };
        (call.arguments.iter().enumerate())
            .filter(|(position, _)| self.is_changed_by(call.callee, *position))
            .filter_map(|(position, argument)| {
                ChangedRoot::place_changed_by(argument, call.parameter(position))
            })
            .map(|place| place.span)
            .collect()
    }

    fn is_changed_by(&self, callee: &TypedExpr, position: usize) -> bool {
        self.0.places.called_function(callee).is_some()
            || (self.0.places).changed_by_the_prelude(callee, position)
            || self.0.forms.write_mut_before(callee, position)
    }
}
