use std::borrow::Borrow;

use super::held_closures::Copying;
use super::undecided_copies::UndecidedCopies;
use crate::types::{ClosureKind, CopyRules, SingleInstantiations, Type, TypedProgram};

pub struct InstantiatedCopies<'a> {
    copy: CopyRules<'a>,
    program: &'a TypedProgram,
}

impl<'a> InstantiatedCopies<'a> {
    pub fn new(program: &'a TypedProgram) -> Self {
        Self {
            copy: CopyRules::new(&program.declarations, &program.generics),
            program,
        }
    }

    pub fn rules(&self) -> &CopyRules<'a> {
        &self.copy
    }

    pub(super) fn program(&self) -> &'a TypedProgram {
        self.program
    }

    pub(super) fn is_copy(&self, value: &Type) -> bool {
        self.hold_when(value, |_| None)
    }

    pub(super) fn is_copy_with_its_closures(&self, value: &Type) -> bool {
        self.hold_when(value, |part| {
            matches!(part, Type::Function(..)).then_some(true)
        })
    }

    pub(super) fn of_type(&self, value: &Type) -> Copying {
        if self.is_copy(value) {
            Copying::Copies
        } else if self.hold_when(value, |part| self.may_copy(part)) {
            Copying::Undecided
        } else {
            Copying::Moves
        }
    }

    pub(super) fn of_parts(&self, parts: impl Iterator<Item = impl Borrow<Type>>) -> Copying {
        (parts.map(|part| self.of_type(part.borrow())))
            .max()
            .unwrap_or(Copying::Copies)
    }

    fn hold_when(&self, value: &Type, undecided: impl Fn(&Type) -> Option<bool>) -> bool {
        (self.copy.path_rules()).hold_when(value, |part| {
            (self.is_instantiated_at_copy(part)).or_else(|| undecided(part))
        })
    }

    fn may_copy(&self, part: &Type) -> Option<bool> {
        match part {
            Type::Function(kind, _, _) => Some(*kind == ClosureKind::Fn),
            Type::Generic(generic) => {
                let instance = self.instantiations().type_of(*generic)?;
                (self.of_type(instance) != Copying::Moves).then_some(true)
            }
            _ => (UndecidedCopies::new(&self.copy, self.program.declarations.types())
                .include(part))
            .then_some(true),
        }
    }

    fn instantiations(&self) -> &'a SingleInstantiations {
        &self.program.ownership.single_instantiations
    }

    fn is_instantiated_at_copy(&self, part: &Type) -> Option<bool> {
        let Type::Generic(generic) = part else {
            return None;
        };
        if self.instantiations().is_undecided(*generic) {
            return Some(true);
        }
        let instance = self.instantiations().type_of(*generic)?;
        self.copy.is_copy(instance).then_some(true)
    }
}
