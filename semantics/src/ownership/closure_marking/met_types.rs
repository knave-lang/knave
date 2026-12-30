use crate::core::ReferenceKind;
use crate::ownership::loans::{BorrowHoldingTypes, CaptureUses};
use crate::types::owners::PlainDrop;
use crate::types::{Type, TypedLambda};

pub struct MetTypes<'l> {
    closure: &'l TypedLambda,
    captured: Vec<&'l Type>,
}

impl<'l> MetTypes<'l> {
    pub fn new(closure: &'l TypedLambda, captured: Vec<&'l Type>) -> Self {
        Self { closure, captured }
    }

    pub fn are_known(&self, plain: &PlainDrop) -> bool {
        let captured = self.captured.iter().copied();
        let parameters = (self.closure.params.iter()).map(|parameter| &parameter.ty);
        (captured.chain(parameters).chain(self.result())).all(|ty| plain.knows_every_part(ty))
    }

    pub fn may_lend_a_capture_out(&self, borrowing: &BorrowHoldingTypes) -> bool {
        (self.result().into_iter().chain(self.changed())).any(|ty| borrowing.include(ty))
    }

    fn result(&self) -> Option<&'l Type> {
        self.closure.body.tail().map(|tail| &tail.ty)
    }

    fn changed(&self) -> impl Iterator<Item = &'l Type> {
        let parameters = (self.closure.params.iter()).filter_map(|parameter| match &parameter.ty {
            Type::Mut(_, changed) => Some(changed.as_ref()),
            _ => None,
        });
        let captures = (CaptureUses::in_body_of(self.closure).into_iter())
            .filter(|captured| captured.kind == ReferenceKind::Mutable)
            .map(|captured| match captured.ty {
                Type::Mut(_, changed) => changed.as_ref(),
                changed => changed,
            });
        parameters.chain(captures)
    }
}
