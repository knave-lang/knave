use rustc_hash::FxHashSet;

use super::covariant_parameters::CovariantParameters;
use crate::core::BindingId;
use crate::types::{Lifetime, Type, TypedProgram};

pub(super) struct ShrinkingTypes<'a> {
    program: &'a TypedProgram,
    covariant: CovariantParameters<'a>,
    visiting: FxHashSet<BindingId>,
}

impl<'a> ShrinkingTypes<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            covariant: CovariantParameters::new(program),
            visiting: FxHashSet::default(),
        }
    }

    pub(super) fn include(&mut self, ty: &Type) -> bool {
        if !self.holds_lifetime(ty) {
            return true;
        }
        match ty {
            Type::Ref(Lifetime::Elided, referent) => self.include(referent),
            Type::Named(binding, arguments) => {
                self.definition_shrinks(*binding)
                    && (arguments.iter().enumerate()).all(|(position, argument)| {
                        self.argument_shrinks(*binding, position, argument)
                    })
            }
            _ => false,
        }
    }

    fn holds_lifetime(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty) || self.program.borrow_lifetimes(ty) > 0
    }

    fn argument_shrinks(&mut self, binding: BindingId, position: usize, argument: &Type) -> bool {
        !self.holds_lifetime(argument)
            || (self.covariant.include(binding, position) && self.include(argument))
    }

    fn definition_shrinks(&mut self, binding: BindingId) -> bool {
        if !self.visiting.insert(binding) {
            return true;
        }
        let types = self.program.declarations.types();
        let shrinks = if let Some(definition) = types.structs().get(binding) {
            definition.lifetimes.is_empty()
                && (definition.fields.iter()).all(|(_, field)| self.include(field))
        } else if let Some(definition) = types.enums().get(binding) {
            definition.lifetimes.is_empty()
                && (definition.payload_types()).all(|payload| self.include(payload))
        } else {
            types.rust_types().is_slice(binding)
        };
        self.visiting.remove(&binding);
        shrinks
    }
}
