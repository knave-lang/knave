use super::opened_tail::OpenedTail;
use crate::types::{TypedArm, TypedBlock, TypedBodyItem, TypedExpr, TypedMatch, TypedProgram};

pub enum WrittenBody<'t> {
    Value(&'t TypedExpr),
    Block,
}

pub enum WrittenArm<'t> {
    OpenedMatch(&'t TypedMatch, &'t TypedArm),
    Body(WrittenBody<'t>),
}

impl<'t> WrittenBody<'t> {
    pub fn of(body: &'t TypedBlock) -> Self {
        match body.items.as_slice() {
            [TypedBodyItem::Expr(only)] => Self::Value(only),
            _ => Self::Block,
        }
    }
}

impl<'t> WrittenArm<'t> {
    pub fn of(body: &'t TypedBlock, program: &TypedProgram) -> Self {
        let written = WrittenBody::of(body);
        if let WrittenBody::Value(only) = written
            && let Some(OpenedTail::SureMatch(matched, arm)) = OpenedTail::of(only, program)
        {
            return Self::OpenedMatch(matched, arm);
        }
        Self::Body(written)
    }
}
