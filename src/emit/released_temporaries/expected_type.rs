use crate::emit::owner_rules::OwnerRules;
use crate::emit::path_step::PathStep;
use crate::types::{PassedCall, TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct ExpectedType<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> ExpectedType<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn may_differ_at(self, path: &[&TypedExpr]) -> bool {
        let [.., form, item] = path else {
            return false;
        };
        let outside = &path[..path.len() - 1];
        if matches!(form.kind, TypedExprKind::Borrow(..)) {
            return self.may_differ_at(outside);
        }
        (PathStep::first_of(&[form, item]).passed_argument())
            .is_some_and(|(call, position)| self.may_differ_in(call, position, outside))
    }

    fn may_differ_in(self, call: PassedCall<'_>, position: usize, outside: &[&TypedExpr]) -> bool {
        let argument = &call.arguments[position];
        (argument.layers_collapsed_onto_a_shared_reference()).is_some()
            || self.takes_its_type_from_the_result(call, position) && self.may_differ_at(outside)
    }

    fn takes_its_type_from_the_result(self, call: PassedCall<'_>, position: usize) -> bool {
        (self.rules.signatures().of(call.callee))
            .is_some_and(|signature| signature.shape().shares_a_generic_with_the_result(position))
    }
}
