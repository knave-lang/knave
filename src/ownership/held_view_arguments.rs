use rustc_hash::FxHashMap;

use super::functions::FunctionTable;
use super::view_passing::ViewPassing;
use crate::core::BindingId;
use crate::types::{
    GenericSignatures, HeldGenerics, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub(super) struct HeldViewArguments<'a> {
    function_params: &'a FxHashMap<BindingId, Vec<Type>>,
    held: &'a HeldGenerics,
    views: &'a ViewPassing,
}

impl<'a> HeldViewArguments<'a> {
    pub(super) fn new(
        function_params: &'a FxHashMap<BindingId, Vec<Type>>,
        held: &'a HeldGenerics,
        views: &'a ViewPassing,
    ) -> Self {
        Self {
            function_params,
            held,
            views,
        }
    }

    pub(super) fn held_generics(
        program: &TypedProgram,
        functions: &FunctionTable,
        function_params: &FxHashMap<BindingId, Vec<Type>>,
    ) -> HeldGenerics {
        let checked_parameters = (functions.definition_bindings())
            .filter_map(|function| {
                let info = functions.definition(function)?;
                Some((
                    function,
                    info.params.iter().map(|slot| slot.ty.clone()).collect(),
                ))
            })
            .collect();
        let signatures = GenericSignatures::of(program, &checked_parameters);
        HeldGenerics::of(program, &signatures, function_params)
    }

    pub(super) fn borrow_in(&self, program: &mut TypedProgram) {
        let definitions = (program.modules.iter_mut()).flat_map(|module| &mut module.definitions);
        for definition in definitions {
            self.borrow_views(&mut definition.value);
        }
    }

    fn borrow_views(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Call(callee, arguments) = &mut expr.kind
            && let TypedExprKind::Leaf(TypedLeaf::Global(function)) = callee.kind
            && let Some(params) = self.function_params.get(&function)
            && let Type::Function(_, instantiated, _) = &mut callee.ty
        {
            let passed = params
                .iter()
                .zip(instantiated.iter_mut())
                .zip(arguments.iter_mut());
            for ((param, instantiated), argument) in passed {
                if self.passes_view_to_held_generic(param, argument) {
                    argument.write_shared_borrow();
                    *instantiated = argument.value.ty.clone();
                }
            }
        }
        for child in expr.children_mut() {
            self.borrow_views(child);
        }
    }

    fn passes_view_to_held_generic(&self, param: &Type, argument: &TypedArgument) -> bool {
        self.views.passed_view(param, argument).is_some_and(|view| {
            self.held.contains(view.generic)
                && !matches!(view.referent, Type::Generic(held) if self.held.contains(*held))
        })
    }
}
