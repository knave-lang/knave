use rustc_hash::FxHashMap;

use super::literal_kind::LiteralKind;
use crate::core::BindingId;
use crate::types::GenericAnswer;
use crate::types::function_uses::FunctionUses;
use crate::types::pinning::InstantiationReport;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedProgram};

#[derive(Clone, Copy)]
pub struct OpenProgram<'a> {
    report: &'a InstantiationReport,
    typed: &'a TypedProgram,
}

impl<'a> OpenProgram<'a> {
    pub fn new(report: &'a InstantiationReport, typed: &'a TypedProgram) -> Self {
        Self { report, typed }
    }

    pub(in crate::types) fn typed(&self) -> &'a TypedProgram {
        self.typed
    }

    pub(in crate::types) fn uses_of(&self, function: BindingId) -> Option<&'a FunctionUses> {
        self.report.uses_of(function)
    }

    pub(in crate::types) fn literal_kind(&self, generic: GenericId) -> Option<LiteralKind> {
        self.typed.literal_generics.kind_of(generic)
    }

    pub(in crate::types) fn is_open_literal(&self, generic: GenericId) -> bool {
        self.literal_kind(generic).is_some()
    }

    pub(in crate::types) fn literal_for(
        &self,
        generic: GenericId,
        later: &TypedDefinition,
    ) -> Option<GenericId> {
        let target = self.uses_of(later.binding)?.target();
        (target.types_given(&later.scheme.body)).param_given(&Type::Generic(generic))
    }

    pub(in crate::types) fn meets_bounds_of(&self, generic: GenericId, ty: &Type) -> bool {
        let traits = self.typed.declarations.traits().table();
        let replacement = FxHashMap::from_iter([(generic, ty.clone())]);
        (self.typed.generics.get(&generic).into_iter())
            .flat_map(|param| &param.bounds)
            .all(|bound| {
                traits.satisfies(
                    &bound.substituted(&replacement),
                    ty,
                    &GenericAnswer::never(),
                )
            })
    }
}
