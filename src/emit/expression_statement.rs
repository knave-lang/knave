use std::borrow::Cow;

use super::emitted_value::EmittedValue;
use super::fragment::{Code, Precedence};
use super::preceded_code::PrecededCode;
use crate::types::{Type, TypedExpr};

pub type StatementPlace = for<'e> fn(&'e TypedExpr) -> ExpressionStatement<'e>;

#[derive(Clone, Copy)]
enum Position {
    Leading,
    Tail,
    Body,
}

#[derive(Clone)]
pub struct ExpressionStatement<'e> {
    expression: Cow<'e, TypedExpr>,
    position: Position,
}

impl ExpressionStatement<'_> {
    const TERMINATOR: &'static str = ";";

    pub fn leading<'e>(expression: &'e TypedExpr) -> ExpressionStatement<'e> {
        ExpressionStatement {
            expression: Cow::Borrowed(expression),
            position: Position::Leading,
        }
    }

    pub fn tail<'e>(expression: &'e TypedExpr) -> ExpressionStatement<'e> {
        ExpressionStatement {
            expression: Cow::Borrowed(expression),
            position: Position::Tail,
        }
    }

    pub fn body<'e>(expression: &'e TypedExpr) -> ExpressionStatement<'e> {
        ExpressionStatement {
            expression: Cow::Borrowed(expression),
            position: Position::Body,
        }
    }

    pub fn enclosed(&self, preceded: PrecededCode) -> Code {
        match self.position {
            Position::Leading | Position::Tail => preceded.into_statement(),
            Position::Body => preceded.into_body(),
        }
    }

    pub fn terminated(&self, code: Code) -> Code {
        match self.position {
            Position::Tail | Position::Body => code,
            Position::Leading => {
                let terminator = self.terminator_after(&code);
                Code::joined(vec![code, Code::atom(terminator)], Precedence::Block)
            }
        }
    }

    fn terminator_after(&self, code: &Code) -> &'static str {
        let ends_with_block =
            code.precedence == Precedence::Block && Type::unit() == self.expression.ty;
        if ends_with_block {
            ""
        } else {
            Self::TERMINATOR
        }
    }
}

impl EmittedValue for ExpressionStatement<'_> {
    fn expression(&self) -> &TypedExpr {
        &self.expression
    }

    fn with_expression(&self, expression: TypedExpr) -> Self {
        Self {
            expression: Cow::Owned(expression),
            position: self.position,
        }
    }

    fn outlives_its_statement(&self) -> bool {
        false
    }

    fn precedes_other_statements(&self) -> bool {
        matches!(self.position, Position::Leading)
    }
}
