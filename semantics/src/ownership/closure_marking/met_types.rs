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
        (captured.chain(parameters).chain(self.result())).all(|ty| plain.every_part(ty).is_some())
    }

    pub fn may_lend_a_capture_out(
        &self,
        plain: &PlainDrop,
        borrowing: &BorrowHoldingTypes,
    ) -> bool {
        (self.result().into_iter().chain(self.changed_captures())).any(|ty| borrowing.include(ty))
            || (self.changed_through_parameters(plain).iter()).any(|ty| borrowing.include(ty))
    }

    fn result(&self) -> Option<&'l Type> {
        self.closure.body.tail().map(|tail| &tail.ty)
    }

    fn changed_captures(&self) -> impl Iterator<Item = &'l Type> {
        (CaptureUses::in_body_of(self.closure).into_iter())
            .filter(|captured| captured.kind == ReferenceKind::Mutable)
            .map(|captured| captured.ty)
    }

    fn changed_through_parameters(&self, plain: &PlainDrop) -> Vec<Type> {
        (self.closure.params.iter())
            .filter_map(|parameter| plain.every_part(&parameter.ty))
            .flatten()
            .filter_map(|part| match part {
                Type::Mut(_, changed) => Some(changed.as_ref().clone()),
                _ => None,
            })
            .collect()
    }
}
