use rustc_hash::{FxHashMap, FxHashSet};

use super::returned_parameters::ReturnedParameters;
use crate::core::BindingId;
use crate::types::{
    OpaqueTypes, ProgramDefinitions, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct FunctionLocals {
    names: FxHashMap<BindingId, TypedExpr>,
    positions_returned: FxHashMap<BindingId, FxHashSet<usize>>,
}

impl FunctionLocals {
    pub fn of(program: &TypedProgram) -> Self {
        let opaque_types = OpaqueTypes::new(program.declarations.types().rust_types());
        let returned = ReturnedParameters::new(program);
        let mut locals = Self {
            names: FxHashMap::default(),
            positions_returned: FxHashMap::default(),
        };
        (ProgramDefinitions::new(program).judged_of_user())
            .flat_map(|definition| definition.value.let_bindings())
            .filter(|(binder, _)| binder.ty.holds_function())
            .filter(|(binder, _)| !binder.shows_its_type(opaque_types))
            .for_each(|(binder, value)| locals.record(binder, (value, &returned)));
        locals
    }

    fn record(
        &mut self,
        binder: &TypedBinder,
        (value, returned): (&TypedExpr, &ReturnedParameters),
    ) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(..) | TypedLeaf::Local(_)) => {
                self.names.insert(binder.binding, value.clone());
            }
            TypedExprKind::Fn(closure) => {
                let positions = returned.positions(closure, &value.ty);
                self.positions_returned.insert(binder.binding, positions);
            }
            _ => {}
        }
    }

    pub fn function<'e>(&'e self, callee: &'e TypedExpr) -> &'e TypedExpr {
        let TypedExprKind::Leaf(TypedLeaf::Local(local)) = callee.kind else {
            return callee;
        };
        (self.names.get(&local)).map_or(callee, |function| self.function(function))
    }

    pub fn closure_returns(&self, closure: &TypedExpr, position: usize) -> Option<bool> {
        let TypedExprKind::Leaf(TypedLeaf::Local(local)) = closure.kind else {
            return None;
        };
        let returned = self.positions_returned.get(&local)?;
        Some(returned.contains(&position))
    }
}
