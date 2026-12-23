use rustc_hash::{FxHashMap, FxHashSet};

use super::call_signatures::CallSignatures;
use super::carried_closures::CarriedClosures;
use super::closure_use_search::ClosureUseSearch;
use super::function_parameters::FunctionParameters;
use super::parameter_passes::ParameterPasses;
use super::pass_graph::PassGraph;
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
    pub function_parameters: FunctionParameters,
    pub signatures: CallSignatures<'a>,
    pub written_parameter_kinds: FxHashMap<BindingId, ClosureKind>,
    pub passes: ParameterPasses,
    pub borrowing_lambdas: &'a FxHashMap<BindingId, FxHashSet<BindingId>>,
}

impl KindSources<'_> {
    pub(super) fn parameter_passes(
        program: &TypedProgram,
        parameters: &FunctionParameters,
        signatures: &CallSignatures<'_>,
    ) -> ParameterPasses {
        let written = Self::written_parameter_kinds(program);
        let search = ClosureUseSearch::new(parameters, signatures).over(program);
        let unwritten = (parameters.all()).filter(|parameter| !written.contains_key(parameter));
        let carried = CarriedClosures::of(program, search.uses(), unwritten);
        let graph = PassGraph::of(search.uses(), |parameter| {
            !written.contains_key(&parameter) && !carried.contains(parameter)
        });
        ParameterPasses {
            carried,
            graph,
            alias_origins: search.into_alias_origins(),
        }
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
