use rustc_hash::FxHashMap;

use super::closure_passes::ClosurePasses;
use super::closure_use_search::ClosureUseSearch;
use super::function_parameters::FunctionParameters;
use super::held_closures::{BindingDepths, CallSignatures};
use super::instantiated_copies::InstantiatedCopies;
use super::parameter_passes::ParameterPasses;
use crate::core::{BindingArena, BindingId};
use crate::types::{
    ClosureKind, Declarations, TemplateBorrows, Type, TypedExprKind, TypedModule, TypedProgram,
};

pub struct KindSources<'a> {
    pub declarations: &'a Declarations,
    pub copy: InstantiatedCopies<'a>,
    pub bindings: &'a BindingArena,
    pub template_borrows: &'a TemplateBorrows,
    pub function_parameters: FunctionParameters,
    pub signatures: CallSignatures<'a>,
    pub written_parameter_kinds: FxHashMap<BindingId, ClosureKind>,
    pub passes: ParameterPasses,
    pub closure_passes: ClosurePasses<'a>,
    pub binding_depths: BindingDepths,
}

impl<'a> KindSources<'a> {
    pub fn of(program: &'a TypedProgram, modules: &[TypedModule]) -> Self {
        let function_parameters = FunctionParameters::of(modules);
        let signatures = CallSignatures::of(modules, &program.templates.borrows);
        let written_parameter_kinds = Self::written_parameter_kinds(modules);
        let search = ClosureUseSearch::new(&function_parameters, &signatures).over(modules);
        let passes = ParameterPasses::of(search, &written_parameter_kinds)
            .taken_by_functions(program, modules);
        Self {
            declarations: &program.declarations,
            copy: InstantiatedCopies::new(program),
            bindings: &program.bindings,
            template_borrows: &program.templates.borrows,
            function_parameters,
            signatures,
            written_parameter_kinds,
            passes,
            closure_passes: ClosurePasses::new(program).of_every_closure(modules),
            binding_depths: BindingDepths::of(modules),
        }
    }

    fn written_parameter_kinds(modules: &[TypedModule]) -> FxHashMap<BindingId, ClosureKind> {
        modules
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
