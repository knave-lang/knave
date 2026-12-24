use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{Lifetime, Type, TypedProgram};

pub(super) struct ShrinkingTypes<'a> {
    program: &'a TypedProgram,
    visiting: FxHashSet<BindingId>,
}

impl<'a> ShrinkingTypes<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            visiting: FxHashSet::default(),
        }
    }

    pub(super) fn include(&mut self, ty: &Type) -> bool {
        if !self.program.type_holds_borrow(ty) {
            return true;
        }
        match ty {
            Type::Ref(Lifetime::Elided, referent) => self.include(referent),
            Type::Named(binding, arguments) => {
                self.definition_shrinks(*binding)
                    && arguments.iter().all(|argument| self.include(argument))
            }
            _ => false,
        }
    }

    fn definition_shrinks(&mut self, binding: BindingId) -> bool {
        if !self.visiting.insert(binding) {
            return true;
        }
        let types = self.program.declarations.types();
        let shrinks = if let Some(definition) = types.structs().get(binding) {
            (definition.fields.iter()).all(|(_, field)| self.include(field))
        } else if let Some(definition) = types.enums().get(binding) {
            (definition.payload_types()).all(|payload| self.include(payload))
        } else {
            types.rust_types().is_slice(binding)
        };
        self.visiting.remove(&binding);
        shrinks
    }
}
