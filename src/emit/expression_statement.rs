use std::borrow::Cow;

use super::emitted_value::EmittedValue;
use super::fragment::{Code, Fragment, Precedence};
use super::template::{PrecededCode, StatementStart};
use crate::types::{Type, TypedExpr};

pub type StatementPlace = for<'e> fn(&'e TypedExpr) -> ExpressionStatement<'e>;

#[derive(Clone, Copy)]
enum Position {
    Leading,
    Tail,
    Arm,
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

    pub fn arm<'e>(expression: &'e TypedExpr) -> ExpressionStatement<'e> {
        ExpressionStatement {
            expression: Cow::Borrowed(expression),
            position: Position::Arm,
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
            Position::Arm | Position::Body => preceded.into_body(),
        }
    }

    pub fn on_new_line(&self, code: Code) -> Vec<Fragment> {
        let mut fragments = vec![Fragment::Newline];
        fragments.extend(self.terminated(code).fragments);
        fragments
    }

    pub fn terminated(&self, code: Code) -> Code {
        match self.position {
            Position::Body => code,
            Position::Tail | Position::Arm => StatementStart::new(code).into_code(),
            Position::Leading => {
                let code = StatementStart::new(code).into_code();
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

#[cfg(test)]
mod tests {
    use super::{ExpressionStatement, StatementPlace};
    use crate::emit::fragment::{Code, Fragment};
    use crate::emit::template::OwnerBlockFixture;
    use crate::emit::template::PrecededCode;
    use crate::emit::test_program::TestProgram;

    struct StatementFixture;

    impl StatementFixture {
        fn terminated(place: StatementPlace) -> String {
            Self::at(place, |statement| {
                statement.terminated(OwnerBlockFixture::indexed())
            })
        }

        fn enclosed(place: StatementPlace) -> String {
            let ahead = Fragment::Text("let owner;".to_string());
            Self::at(place, |statement| {
                statement.enclosed(PrecededCode::new(vec![ahead], Code::atom("size")))
            })
        }

        fn at(
            place: StatementPlace,
            write: impl FnOnce(ExpressionStatement<'_>) -> Code,
        ) -> String {
            let program = TestProgram::new("(defn main () (local size 1) (println size))");
            write(place(program.last_let_value("main"))).text()
        }
    }

    #[test]
    fn puts_an_indexed_owner_block_that_starts_a_statement_in_parentheses() {
        assert_eq!(
            StatementFixture::terminated(ExpressionStatement::leading),
            "({ &v })[0];"
        );
        for place in [ExpressionStatement::tail, ExpressionStatement::arm] {
            assert_eq!(StatementFixture::terminated(place), "({ &v })[0]");
        }
    }

    #[test]
    fn an_arm_or_a_closure_body_holds_its_statements_in_a_block() {
        for place in [ExpressionStatement::arm, ExpressionStatement::body] {
            assert_eq!(StatementFixture::enclosed(place), "{\nlet owner;\nsize\n}");
        }
        for place in [ExpressionStatement::leading, ExpressionStatement::tail] {
            assert_eq!(StatementFixture::enclosed(place), "let owner;size");
        }
    }

    #[test]
    fn leaves_the_body_of_a_closure_as_it_is() {
        assert_eq!(
            StatementFixture::terminated(ExpressionStatement::body),
            "{ &v }[0]"
        );
    }
}
