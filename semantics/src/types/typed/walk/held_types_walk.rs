use super::held_unknowns::HeldUnknowns;
use crate::core::BindingId;
use crate::types::ty::{GenericBinding, Type};
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) trait CalleeHeldTypes {
    fn read(&self, global_type: &Type) -> Type;

    fn recorded(&self, callee: BindingId) -> Option<RecordedHeld>;

    fn rewritten_parameters(&self, callee: BindingId) -> Option<&[Type]>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::types) struct RecordedHeld {
    pub(in crate::types) signature: Type,
    pub(in crate::types) held: Vec<Type>,
}

pub(in crate::types) struct HeldTypesWalk<'s, S> {
    callees: &'s S,
    held: HeldUnknowns,
}

impl<'s, S: CalleeHeldTypes> HeldTypesWalk<'s, S> {
    pub(in crate::types) fn held_in(callees: &'s S, body: &TypedExpr) -> HeldUnknowns {
        let mut walk = Self {
            callees,
            held: HeldUnknowns::default(),
        };
        walk.add_held_in(body);
        walk.held
    }

    pub(in crate::types) fn held_through(
        callees: &S,
        callee: BindingId,
        callee_type: &Type,
    ) -> Vec<Type> {
        let Some(recorded) = callees.recorded(callee) else {
            return Vec::new();
        };
        GenericBinding::of(&recorded.signature, callee_type).substitute(&recorded.held)
    }

    fn add_held_in(&mut self, expr: &TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(callee, _)) = expr.kind {
            let global_type = self.callees.read(&expr.ty);
            self.add_held_by_global(callee, &global_type);
            for through in Self::held_through(self.callees, callee, &global_type) {
                self.held.add_held_by_value(&through);
            }
        }
        for child in expr.children() {
            self.add_held_in(child);
        }
    }

    fn add_held_by_global(&mut self, global: BindingId, global_type: &Type) {
        let (Type::Function(_, parameters, result), Some(rewritten)) =
            (global_type, self.callees.rewritten_parameters(global))
        else {
            self.held.add_held_by_value(global_type);
            return;
        };
        for (parameter, rewritten) in parameters.iter().zip(rewritten) {
            if rewritten.is_reference() && !parameter.is_reference() {
                self.held.add_held_behind_reference(parameter);
            } else {
                self.held.add_held_by_value(parameter);
            }
        }
        self.held.add_held_by_value(result);
    }
}
