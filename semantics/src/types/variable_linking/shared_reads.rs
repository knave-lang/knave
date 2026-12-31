use crate::core::BindingId;
use crate::source::Span;
use crate::types::TraitTable;
use crate::types::fields::FieldReadSelection;
use crate::types::traits::OpenAnswer;
use crate::types::ty::{Type, TypeVar};
use crate::types::unifier::Unifier;

pub(super) struct SharedReads<'a> {
    unifier: &'a mut Unifier,
    traits: &'a TraitTable,
}

impl<'a> SharedReads<'a> {
    pub(super) fn new(unifier: &'a mut Unifier, traits: &'a TraitTable) -> Self {
        Self { unifier, traits }
    }

    pub(super) fn share(&mut self, vars: &[TypeVar], span: Span) -> bool {
        let mut shared = false;
        for var in vars {
            shared |= self.share_owner(*var, span);
        }
        shared
    }

    fn share_owner(&mut self, owner: TypeVar, span: Span) -> bool {
        let mut apart: Vec<(BindingId, Type)> = Vec::new();
        let mut shared = false;
        for (field, read) in self.field_reads(owner) {
            let same_field = apart.iter().filter(|(known, _)| *known == field);
            let known: Vec<&Type> = same_field.map(|(_, read)| read).collect();
            if known.iter().any(|known| self.is_one_type(known, &read)) {
                continue;
            }
            if (known.iter()).any(|known| self.become_one_type(known, &read, span)) {
                shared = true;
            } else {
                apart.push((field, read));
            }
        }
        shared
    }

    fn field_reads(&self, owner: TypeVar) -> Vec<(BindingId, Type)> {
        (self.unifier.substitution().bounds(owner).iter())
            .filter(|bound| FieldReadSelection::reads_field(self.traits, bound))
            .filter_map(|bound| Some((bound.binding, bound.argument.clone()?)))
            .collect()
    }

    fn become_one_type(&mut self, known: &Type, read: &Type, span: Span) -> bool {
        if self.may_be_one_type(known, read) {
            self.unifier.unify(known, read, span).ok();
        }
        self.is_one_type(known, read)
    }

    fn may_be_one_type(&self, left: &Type, right: &Type) -> bool {
        match (
            self.unifier.substitution().shallow(left),
            self.unifier.substitution().shallow(right),
        ) {
            (Type::Var(_), Type::Var(_)) => true,
            (Type::Var(var), value) | (value, Type::Var(var)) => {
                self.may_meet_bounds(var, &self.unifier.substitution().resolve(&value))
            }
            (left, right) => (left.parts().iter().zip(right.parts()))
                .all(|(left, right)| self.may_be_one_type(left, right)),
        }
    }

    fn may_meet_bounds(&self, var: TypeVar, value: &Type) -> bool {
        (self.unifier.substitution().bounds(var).iter())
            .all(|bound| (self.traits).satisfies(bound, value, &OpenAnswer::new(|_| None)))
    }

    fn is_one_type(&self, left: &Type, right: &Type) -> bool {
        self.unifier.substitution().resolve(left) == self.unifier.substitution().resolve(right)
    }
}
