use rustc_hash::{FxHashMap, FxHashSet};

use super::call_signatures::CallSignatures;
use super::carried_closures::CarriedClosures;
use crate::core::{BindingArena, BindingId};
use crate::types::{
    ClosureKind, Declarations, GenericId, GenericParam, TemplateBorrows, Type, TypedExprKind,
    TypedProgram,
};

pub struct KindSources<'a> {
    pub declarations: &'a Declarations,
    pub generics: &'a FxHashMap<GenericId, GenericParam>,
    pub bindings: &'a BindingArena,
    pub template_borrows: &'a TemplateBorrows,
    pub function_parameters: FxHashMap<BindingId, Vec<BindingId>>,
    pub signatures: CallSignatures<'a>,
    pub written_parameter_kinds: FxHashMap<BindingId, ClosureKind>,
    pub carried: CarriedClosures,
    pub borrowing_lambdas: &'a FxHashMap<BindingId, FxHashSet<BindingId>>,
}

impl KindSources<'_> {
    pub fn function_parameters(program: &TypedProgram) -> FxHashMap<BindingId, Vec<BindingId>> {
        program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((
                    definition.binding,
                    lambda.params.iter().map(|param| param.binding).collect(),
                )),
                _ => None,
            })
            .collect()
    }

    pub fn written_parameter_kinds(program: &TypedProgram) -> FxHashMap<BindingId, ClosureKind> {
        program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(&lambda.params),
                _ => None,
            })
            .flatten()
            .filter_map(|param| match &param.ty {
                Type::Function(kind, _, _) if param.annotated && *kind != ClosureKind::Fn => {
                    Some((param.binding, *kind))
                }
                _ => None,
            })
            .collect()
    }
}
