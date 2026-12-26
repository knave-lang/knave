use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{GenericId, Type, TypedProgram};

pub(super) struct CovariantParameters<'a> {
    program: &'a TypedProgram,
    assumed: FxHashSet<(BindingId, usize)>,
}

impl<'a> CovariantParameters<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            assumed: FxHashSet::default(),
        }
    }

    pub(super) fn include(&mut self, definition: BindingId, position: usize) -> bool {
        if !self.assumed.insert((definition, position)) {
            return true;
        }
        let types = self.program.declarations.types();
        if let Some(structure) = types.structs().get(definition) {
            let parameter = structure.params[position].id;
            (structure.fields.iter()).all(|(_, field)| self.keep_covariant(parameter, field))
        } else if let Some(enumeration) = types.enums().get(definition) {
            let parameter = enumeration.params[position].id;
            (enumeration.payload_types()).all(|payload| self.keep_covariant(parameter, payload))
        } else {
            types.rust_types().is_slice(definition)
        }
    }

    fn keep_covariant(&mut self, parameter: GenericId, ty: &Type) -> bool {
        if !ty.mentions(parameter) {
            return true;
        }
        match ty {
            Type::Generic(_) => true,
            Type::Ref(_, referent) => self.keep_covariant(parameter, referent),
            Type::Named(definition, arguments) => {
                (arguments.iter().enumerate()).all(|(position, argument)| {
                    !argument.mentions(parameter)
                        || (self.include(*definition, position)
                            && self.keep_covariant(parameter, argument))
                })
            }
            _ => false,
        }
    }
}
