use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::{
    Borrow, GenericId, RustTypeTable, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub(super) struct HeldViewArguments<'a> {
    function_params: &'a FxHashMap<BindingId, Vec<Type>>,
    held: &'a FxHashSet<GenericId>,
    rust_types: &'a RustTypeTable,
}

impl<'a> HeldViewArguments<'a> {
    pub(super) fn borrow_in(
        program: &mut TypedProgram,
        function_params: &FxHashMap<BindingId, Vec<Type>>,
    ) {
        let arguments = HeldViewArguments {
            function_params,
            held: &program.ownership.generics_held_by_value,
            rust_types: program.declarations.types().rust_types(),
        };
        let definitions = (program.modules.iter_mut()).flat_map(|module| &mut module.definitions);
        for definition in definitions {
            arguments.expr(&mut definition.value);
        }
    }

    fn expr(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Call(callee, arguments) = &mut expr.kind
            && let TypedExprKind::Leaf(TypedLeaf::Global(function)) = callee.kind
            && let Some(params) = self.function_params.get(&function)
        {
            for (param, argument) in params.iter().zip(arguments.iter_mut()) {
                if self.passes_view_to_held_generic(param, argument) {
                    argument.write_shared_borrow();
                }
            }
        }
        for child in expr.children_mut() {
            self.expr(child);
        }
    }

    fn passes_view_to_held_generic(&self, param: &Type, argument: &TypedArgument) -> bool {
        let Type::Ref(_, referent) = param else {
            return false;
        };
        let Type::Generic(generic) = **referent else {
            return false;
        };
        self.held.contains(&generic)
            && argument.borrow == Borrow::None
            && matches!(&argument.value.ty, Type::Ref(_, passed) if self.may_be_unsized(passed))
    }

    fn may_be_unsized(&self, passed: &Type) -> bool {
        match passed {
            Type::Generic(generic) => !self.held.contains(generic),
            Type::Named(binding, _) => self.rust_types.is_slice(*binding),
            other => other.is_held_as_view(),
        }
    }
}
