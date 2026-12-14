use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{
    Borrow, HeldGenerics, RustTypeTable, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub(super) struct HeldViewArguments<'a> {
    function_params: &'a FxHashMap<BindingId, Vec<Type>>,
    held: &'a HeldGenerics,
    rust_types: &'a RustTypeTable,
}

impl<'a> HeldViewArguments<'a> {
    pub(super) fn borrow_in(
        program: &mut TypedProgram,
        function_params: &FxHashMap<BindingId, Vec<Type>>,
        held: &HeldGenerics,
    ) {
        let arguments = HeldViewArguments {
            function_params,
            held,
            rust_types: program.declarations.types().rust_types(),
        };
        let definitions = (program.modules.iter_mut()).flat_map(|module| &mut module.definitions);
        for definition in definitions {
            arguments.borrow_views(&mut definition.value);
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
        let Type::Ref(_, referent) = param else {
            return false;
        };
        let Type::Generic(generic) = **referent else {
            return false;
        };
        self.held.contains(generic)
            && argument.borrow == Borrow::None
            && matches!(&argument.value.ty, Type::Ref(_, passed) if self.may_be_unsized(passed))
    }

    fn may_be_unsized(&self, passed: &Type) -> bool {
        match passed {
            Type::Generic(generic) => !self.held.contains(*generic),
            Type::Named(binding, _) => self.rust_types.is_slice(*binding),
            other => other.is_held_as_view(),
        }
    }
}
