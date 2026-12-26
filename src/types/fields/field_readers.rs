use std::rc::Rc;

use super::field_reader::FieldReader;
use crate::types::declarations::Declarations;
use crate::types::inferred_at::InferredAt;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(in crate::types) struct FieldReaders;

impl FieldReaders {
    pub(in crate::types) fn may_exist(declarations: &Declarations) -> bool {
        let field_traits = declarations.traits().rust_paths().field_traits();
        !field_traits.bindings().is_empty()
    }

    pub(in crate::types) fn of_reached(program: &TypedProgram) -> Vec<FieldReader> {
        Self::among(ProgramDefinitions::new(program).reached(), program)
    }

    pub(in crate::types) fn of(program: &TypedProgram) -> Vec<FieldReader> {
        Self::among(ProgramDefinitions::new(program).iter(), program)
    }

    fn among<'p>(
        definitions: impl Iterator<Item = &'p TypedDefinition>,
        program: &TypedProgram,
    ) -> Vec<FieldReader> {
        if !Self::may_exist(&program.declarations) {
            return Vec::new();
        }
        let field_traits = program.declarations.traits().rust_paths().field_traits();
        let params = definitions.flat_map(|definition| {
            (definition.scheme.params.iter()).map(move |param| (definition.binding, param))
        });
        params
            .flat_map(|(binding, param)| {
                param.bounds.iter().filter_map(move |bound| {
                    let field = field_traits.bindings().field_of(bound.binding)?;
                    Some(FieldReader {
                        binding,
                        owner: param.id,
                        read: bound.argument.clone()?,
                        field: Rc::clone(field),
                        trait_binding: bound.binding,
                        inferred_at: InferredAt::of(&bound.origins),
                    })
                })
            })
            .collect()
    }
}
