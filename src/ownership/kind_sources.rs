use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingArena, BindingId};
use crate::types::{
    ClosureKind, Declarations, GenericId, GenericParam, TemplateBorrows, Type, TypedExprKind,
    TypedLeaf, TypedModule, TypedProgram,
};

pub struct KindSources<'a> {
    pub declarations: &'a Declarations,
    pub generics: &'a FxHashMap<GenericId, GenericParam>,
    pub bindings: &'a BindingArena,
    pub template_borrows: &'a TemplateBorrows,
    pub function_parameters: FxHashMap<BindingId, Vec<BindingId>>,
    pub rust_parameter_kinds: FxHashMap<BindingId, Vec<ClosureKind>>,
    pub written_parameter_kinds: FxHashMap<BindingId, ClosureKind>,
    pub borrowing_lambdas: &'a FxHashMap<BindingId, FxHashSet<BindingId>>,
}

impl<'a> KindSources<'a> {
    pub fn of(program: &'a TypedProgram, modules: &[TypedModule]) -> Self {
        Self {
            declarations: &program.declarations,
            generics: &program.generics,
            bindings: &program.bindings,
            template_borrows: &program.template_borrows,
            function_parameters: Self::function_parameters(modules),
            rust_parameter_kinds: Self::rust_parameter_kinds(modules),
            written_parameter_kinds: Self::written_parameter_kinds(modules),
            borrowing_lambdas: &program.ownership.borrowing_lambdas,
        }
    }

    fn function_parameters(modules: &[TypedModule]) -> FxHashMap<BindingId, Vec<BindingId>> {
        modules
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

    fn rust_parameter_kinds(modules: &[TypedModule]) -> FxHashMap<BindingId, Vec<ClosureKind>> {
        modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| {
                if !matches!(
                    definition.value.kind,
                    TypedExprKind::Leaf(TypedLeaf::Rust(_))
                ) {
                    return None;
                }
                let Type::Function(_, parameters, _) = &definition.scheme.body else {
                    return None;
                };
                let kinds = parameters
                    .iter()
                    .map(|parameter| match parameter {
                        Type::Function(kind, _, _) => *kind,
                        _ => ClosureKind::Fn,
                    })
                    .collect();
                Some((definition.binding, kinds))
            })
            .collect()
    }
}
