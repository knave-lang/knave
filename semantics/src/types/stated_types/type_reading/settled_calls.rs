use std::cell::RefCell;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, Literal};
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub struct SettledCalls {
    by_callee: RefCell<FxHashMap<BindingId, Vec<SettledCall>>>,
}

struct SettledCall {
    callee: Type,
    literal: usize,
    states_the_literal: bool,
}

pub(super) struct LoneLiteral<'e> {
    binding: BindingId,
    callee: &'e Type,
    position: usize,
}

impl<'e> LoneLiteral<'e> {
    pub(super) fn given_to(
        callee: &'e TypedExpr,
        arguments: &[TypedArgument],
        open_positions: &[usize],
    ) -> Option<Self> {
        let (TypedExprKind::Leaf(TypedLeaf::Global(binding, _)), [position]) =
            (&callee.kind, open_positions)
        else {
            return None;
        };
        let is_a_literal = matches!(
            arguments[*position].value.kind,
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(_)))
        );
        is_a_literal.then_some(Self {
            binding: *binding,
            callee: &callee.ty,
            position: *position,
        })
    }

    fn is_settled_by(&self, call: &SettledCall) -> bool {
        self.position == call.literal && *self.callee == call.callee
    }

    fn settled_by(&self, settle: impl FnOnce() -> bool) -> SettledCall {
        SettledCall {
            callee: self.callee.clone(),
            literal: self.position,
            states_the_literal: settle(),
        }
    }
}

impl SettledCalls {
    pub(super) fn state(&self, literal: &LoneLiteral<'_>, settle: impl FnOnce() -> bool) -> bool {
        let mut by_callee = self.by_callee.borrow_mut();
        let calls = by_callee.entry(literal.binding).or_default();
        if let Some(call) = calls.iter().find(|call| literal.is_settled_by(call)) {
            return call.states_the_literal;
        }
        let call = literal.settled_by(settle);
        let states_the_literal = call.states_the_literal;
        calls.push(call);
        states_the_literal
    }
}
