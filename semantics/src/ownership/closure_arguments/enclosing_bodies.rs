use std::cell::OnceCell;

use super::binding_source::BindingSource;
use super::body_entry::BodyEntry;
use crate::core::BindingId;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::loans::type_variables::HeldBorrows;
use crate::ownership::loans::{BodyFacts, BodyWalk, BorrowOrigin, HeldValue, LoanRules};
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::types::{DeclaredTypes, PassedCall, TypedBinder, TypedLambda, TypedProgram};

struct EnclosingBody<'w> {
    lambda: &'w TypedLambda,
    entry: BodyEntry<'w>,
    facts: OnceCell<BodyFacts<'w>>,
}

pub struct EnclosingBodies<'w> {
    declared: DeclaredTypes<'w>,
    rules: &'w LoanRules<'w>,
    borrows: HeldBorrows<'w>,
    bodies: Vec<EnclosingBody<'w>>,
}

impl EnclosingBody<'_> {
    fn parameter(&self, binding: BindingId) -> Option<&TypedBinder> {
        self.lambda
            .params
            .iter()
            .find(|parameter| parameter.binding == binding)
    }

    fn dropped(&self, declared: &DeclaredTypes<'_>, binding: BindingId) -> Option<DroppedValue> {
        OwnedValues::new(self.lambda, self.owner()).unless_held_as_view(binding, declared)
    }

    fn owner(&self) -> ParameterOwner {
        match self.entry {
            BodyEntry::Loop => ParameterOwner::Loop,
            _ => ParameterOwner::Function,
        }
    }

    fn shares_the_facts_around_it(&self) -> bool {
        matches!(self.entry, BodyEntry::Loop)
    }
}

impl<'w> EnclosingBodies<'w> {
    pub fn new(program: &'w TypedProgram, rules: &'w LoanRules<'w>) -> Self {
        Self {
            declared: DeclaredTypes::new(program.declarations.types()),
            rules,
            borrows: HeldBorrows::new(program),
            bodies: Vec::new(),
        }
    }

    pub fn enter(&mut self, lambda: &'w TypedLambda, entry: BodyEntry<'w>) {
        self.bodies.push(EnclosingBody {
            lambda,
            entry,
            facts: OnceCell::new(),
        });
    }

    pub fn leave(&mut self) {
        self.bodies.pop();
    }

    pub fn dropped(&self, binding: BindingId) -> Option<DroppedValue> {
        self.bodies
            .iter()
            .rev()
            .find_map(|body| body.dropped(&self.declared, binding))
    }

    pub fn source(&self, value: HeldValue) -> BindingSource {
        let binding = value.binding();
        let found = self
            .bodies
            .iter()
            .find_map(|body| Some((body.entry, body.parameter(binding)?)));
        match found {
            Some((BodyEntry::ParameterIsTheSource, parameter)) => {
                BindingSource::Parameter(parameter.span)
            }
            Some((BodyEntry::SourceIsUnknown, _)) => BindingSource::Unknown,
            Some((BodyEntry::Passed(call, position), parameter)) => {
                self.source_beside(call, position, parameter)
            }
            Some((BodyEntry::Loop, _)) | None => BindingSource::Origins(self.origins_of(value)),
        }
    }

    fn source_beside(
        &self,
        call: PassedCall<'w>,
        closure: usize,
        parameter: &TypedBinder,
    ) -> BindingSource {
        let takes_every_borrow = (call.arguments.iter().enumerate())
            .filter(|(position, _)| *position != closure)
            .all(|(_, passed)| self.borrows.all_fit_in(&parameter.ty, &passed.value.ty));
        if takes_every_borrow {
            let facts = BodyWalk::new(self.rules).walk_beside(call, closure, &parameter.ty);
            BindingSource::Origins(facts.origins().of_result())
        } else {
            BindingSource::Unknown
        }
    }

    fn origins_of(&self, value: HeldValue) -> Vec<BorrowOrigin> {
        self.bodies
            .iter()
            .filter(|body| !body.shares_the_facts_around_it())
            .flat_map(|body| {
                (self.facts(body).origins()).of_binding(value.binding(), value.kept_captures())
            })
            .collect()
    }

    fn facts<'b>(&self, body: &'b EnclosingBody<'w>) -> &'b BodyFacts<'w> {
        body.facts
            .get_or_init(|| BodyWalk::new(self.rules).walk(body.lambda))
    }
}
