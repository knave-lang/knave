use super::stored_parts::StoredParts;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::part_types::PartTypes;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLambda, TypedProgram, TypedStructExpr};

pub struct OverBorrowedReads<'p> {
    parts: PartTypes<'p>,
}

impl<'p> OverBorrowedReads<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            parts: PartTypes::new(program.declarations.types()),
        }
    }

    pub fn may_reach_the_result_of(&self, lambda: &TypedLambda) -> bool {
        let returns_a_borrowed_reference = (lambda.body.tail())
            .is_some_and(|tail| matches!(&tail.ty, Type::Ref(_, inner) if inner.is_reference()));
        returns_a_borrowed_reference
            && (lambda.body.expressions()).any(|expr| self.are_written_in(expr))
    }

    fn are_written_in(&self, expr: &TypedExpr) -> bool {
        self.borrows_once_more(expr)
            || (expr.children().into_iter()).any(|child| self.are_written_in(child))
    }

    fn borrows_once_more(&self, read: &TypedExpr) -> bool {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &read.kind else {
            return false;
        };
        (self
            .parts
            .at(StoredParts::behind_references(&owner.ty), label))
        .filter(Type::is_reference)
        .is_some_and(|part| read.ty.reference_depth() > part.reference_depth())
    }
}

impl KeptBorrows for OverBorrowedReads<'_> {
    fn part_keeps_every_borrow(&self, _part: &Type, _whole: &Type) -> bool {
        true
    }

    fn layers_coerced_away(&self, _read: &TypedExpr) -> usize {
        0
    }

    fn tells_apart_the_parts_read_by(&self, read: &TypedExpr) -> bool {
        !self.borrows_once_more(read)
    }
}
