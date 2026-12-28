use std::ptr;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::capture_use::CaptureUse;
use super::value_target::ValueTarget;
use crate::core::{BindingId, ReferenceKind};
use crate::types::{CalledOperands, TypedExpr};

pub struct UnevaluatedOperands<'p> {
    own: Rc<FxHashSet<BindingId>>,
    operands: CalledOperands<'p>,
}

impl<'p> UnevaluatedOperands<'p> {
    pub fn new(own: Rc<FxHashSet<BindingId>>, operands: CalledOperands<'p>) -> Self {
        Self { own, operands }
    }

    pub fn hold_all_of(
        &self,
        uses: &[CaptureUse<'_>],
        target: ValueTarget<'_>,
        value: &TypedExpr,
    ) -> bool {
        match target {
            ValueTarget::Operand(callee, position) => {
                self.any_captured_inside(uses, value) && self.operands.leaves_out(callee, position)
            }
            _ => false,
        }
    }

    fn any_captured_inside(&self, uses: &[CaptureUse<'_>], value: &TypedExpr) -> bool {
        uses.iter().any(|used| {
            let is_inside = used.kind == ReferenceKind::Mutable || !ptr::eq(used.read, value);
            is_inside && !self.own.contains(&used.place.root())
        })
    }
}
