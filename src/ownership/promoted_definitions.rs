use super::constant_values::ConstantValues;
use crate::types::constants::{ConstantAnswers, ConstantDefinitions};
use crate::types::{ProgramDefinitions, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct PromotedDefinitions<'p> {
    program: &'p TypedProgram,
    values: ConstantValues<'p>,
    definitions: ProgramDefinitions<'p>,
}

impl<'p> PromotedDefinitions<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            values: ConstantValues::new(program),
            definitions: ProgramDefinitions::new(program),
        }
    }

    pub fn names_an_inlined_template(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = value.kind else {
            return false;
        };
        self.values
            .definition_value(binding)
            .is_some_and(Self::is_template)
    }

    pub fn emits_without_a_static(&self, definition_value: &TypedExpr) -> bool {
        Self::is_template(definition_value)
            || ConstantDefinitions::new(
                self.program,
                &self.definitions,
                &ConstantAnswers::default(),
            )
            .is_const_evaluable(definition_value)
    }

    fn is_template(value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Rust(_)))
    }
}
