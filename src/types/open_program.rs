use super::function_uses::UseKind;
use super::pinning::InstantiationReport;
use super::ty::{GenericId, Type};
use super::typed::{TypedDefinition, TypedExpr, TypedProgram};

#[derive(Clone, Copy)]
pub struct OpenProgram<'a> {
    pub(super) report: &'a InstantiationReport,
    pub(super) typed: &'a TypedProgram,
}

impl<'a> OpenProgram<'a> {
    pub fn new(report: &'a InstantiationReport, typed: &'a TypedProgram) -> Self {
        Self { report, typed }
    }

    pub(super) fn value_and_operands_of(
        &self,
        definition: &'a TypedDefinition,
    ) -> impl Iterator<Item = &'a TypedExpr> + use<'a> {
        let operands = self.typed.type_texts.operands_of(definition.binding);
        std::iter::once(&definition.value).chain(operands)
    }

    pub(super) fn literal_for(
        &self,
        generic: GenericId,
        later: &TypedDefinition,
    ) -> Option<GenericId> {
        let entry = self.report.uses_of(later.binding)?;
        let given = entry.types_given(&later.scheme.body, UseKind::Call);
        (entry.params.iter().zip(&given.types))
            .find(|(_, ty)| **ty == Some(Type::Generic(generic)))
            .map(|(param, _)| *param)
    }
}
