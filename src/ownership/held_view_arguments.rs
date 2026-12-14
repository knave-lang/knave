use rustc_hash::{FxHashMap, FxHashSet};

use super::functions::FunctionTable;
use super::rewrite::ModeRewrite;
use super::view_passing::{PassedView, ViewPassing};
use crate::core::BindingId;
use crate::types::{
    HeldGenerics, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub(super) struct HeldViewArguments<'a> {
    function_params: &'a FxHashMap<BindingId, Vec<Type>>,
    borrowed: FxHashSet<PassedView>,
    views: &'a ViewPassing,
}

impl<'a> HeldViewArguments<'a> {
    pub(super) fn new(
        function_params: &'a FxHashMap<BindingId, Vec<Type>>,
        views: &'a ViewPassing,
        borrowed: FxHashSet<PassedView>,
    ) -> Self {
        Self {
            function_params,
            borrowed,
            views,
        }
    }

    pub(super) fn views_to_borrow(
        program: &TypedProgram,
        functions: &FunctionTable,
        rewrite: &ModeRewrite<'_>,
    ) -> FxHashSet<PassedView> {
        let checked_parameters = |function: BindingId| {
            let info = functions.definition(function)?;
            Some(info.params.iter().map(|slot| slot.ty.clone()).collect())
        };
        let held = HeldGenerics::new(program, &checked_parameters, rewrite.function_params());
        rewrite.views().views_to_borrow(&held)
    }

    pub(super) fn borrow_in(&self, program: &mut TypedProgram) {
        if self.borrowed.is_empty() {
            return;
        }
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
        (self.views.passed_view(param, argument)).is_some_and(|view| self.borrowed.contains(&view))
    }
}
