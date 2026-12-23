use rustc_hash::FxHashMap;

use crate::types::{CopyRules, GenericId, ParamMode, Type, TypedBinder, TypedProgram};

pub struct CopiedParameters<'r, 'p> {
    program: &'p TypedProgram,
    copy: &'r CopyRules<'p>,
}

impl<'r, 'p> CopiedParameters<'r, 'p> {
    pub fn new(program: &'p TypedProgram, copy: &'r CopyRules<'p>) -> Self {
        Self { program, copy }
    }

    pub fn include(&self, parameter: &TypedBinder) -> bool {
        let mode = (self.program.ownership.parameter_modes).mode(parameter.binding);
        mode == Some(ParamMode::Ref) && self.settle_to_copy(&parameter.ty)
    }

    fn settle_to_copy(&self, parameter: &Type) -> bool {
        let pinned = (self.program.ownership.single_instantiations).settled(parameter.referent());
        (self.copy).is_small_copy(&pinned.substitute(&self.literal_types()))
    }

    fn literal_types(&self) -> FxHashMap<GenericId, Type> {
        (self.program.literal_generics.iter())
            .map(|(generic, literal)| (*generic, Type::Primitive(literal.default_type())))
            .collect()
    }
}
