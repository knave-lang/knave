use rustc_hash::{FxHashMap, FxHashSet};

use super::rewrite::ModeRewrite;
use super::view_passing::PassedToGeneric;
use crate::core::BindingId;
use crate::types::modes::FunctionTable;
use crate::types::{
    HeldGenerics, HeldViewBorrow, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub(super) struct HeldViewArguments<'a> {
    rewritten_parameters: &'a FxHashMap<BindingId, Vec<Type>>,
    borrowed: FxHashSet<PassedToGeneric>,
}

impl<'a> HeldViewArguments<'a> {
    pub(super) fn of(
        program: &TypedProgram,
        functions: &FunctionTable,
        rewrite: &'a ModeRewrite<'_>,
    ) -> Self {
        let rewritten_parameters = rewrite.function_params();
        let checked_parameters = |function: BindingId| {
            let info = functions.definition(function)?;
            Some(info.params.iter().map(|slot| slot.ty.clone()).collect())
        };
        let held = HeldGenerics::new(program, &checked_parameters, rewritten_parameters);
        let views = HeldViewBorrow::new(program.declarations.types());
        Self {
            rewritten_parameters,
            borrowed: rewrite.views().to_borrow(&views, &held),
        }
    }

    pub(super) fn borrow_in(&self, program: &mut TypedProgram) {
        if self.borrowed.is_empty() {
            return;
        }
        let views = HeldViewBorrow::new(program.declarations.types());
        let definitions = (program.modules.iter_mut()).flat_map(|module| &mut module.definitions);
        for definition in definitions {
            self.borrow_views(&views, &mut definition.value);
        }
    }

    fn borrow_views(&self, views: &HeldViewBorrow<'_>, expr: &mut TypedExpr) {
        if let TypedExprKind::Call(callee, arguments) = &mut expr.kind
            && let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = callee.kind
            && let Some(parameters) = self.rewritten_parameters.get(&function)
        {
            let positions = views.borrowed_positions(parameters, arguments, |passed| {
                PassedToGeneric::of(passed).is_some_and(|passed| self.borrowed.contains(&passed))
            });
            HeldViewBorrow::write_borrows(&mut callee.ty, arguments, &positions);
        }
        for child in expr.children_mut() {
            self.borrow_views(views, child);
        }
    }
}
