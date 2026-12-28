use std::borrow::Cow;

use super::emitted_value::EmittedValue;
use super::fragment::{Code, Precedence};
use super::preceded_code::PrecededCode;
use super::released_temporaries::BoundNames;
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

    pub fn names<'b, 'p>(&self) -> BoundNames<'b, 'p> {
        match self.position {
            Position::Leading => BoundNames::Unbound,
            Position::Tail | Position::Body => BoundNames::EndOfBlock,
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

#[cfg(test)]
mod tests {
    use super::ExpressionStatement;
    use crate::emit::lent_temporaries::LentTemporaries;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::released_temporaries::BoundNames;
    use crate::emit::test_program::TestProgram;

    struct StatementFixture;

    impl StatementFixture {
        const SOURCE: &str = "
            (type announced (fn ((ref str)) string))
            (defn announced (text) (str text))
            (type first-letter (fn ((ref str)) (ref str)))
            (defn first-letter (text) (subs text 0 1))
            (def longer
              (rust \"if {1}.len() > {0}.len() {{ {1} }} else {{ {0} }}\"
                (where ('a) (fn ((ref 'a str) (ref 'a str)) (ref 'a str)))))
            (defn lent-to-a-call (name)
              (local letter (first-letter (as-str (str name \"-a\"))))
              (len letter))
            (defn lent-to-a-closure ()
              (local n (len ((fn (w) w) (ref (announced \"a\")))))
              n)
            (defn lent-to-a-binding-template ()
              (local n (len (longer (as-str (announced \"a\")) \"b\")))
              n)
            (defn main ())";

        fn owners(function: &str) -> usize {
            let program = TestProgram::new(Self::SOURCE);
            let value = program.last_let_value(function);
            let plan = program.plan();
            let rules = OwnerRules::new(program.program(), &plan, value);
            LentTemporaries::new(&rules, &mut str::to_string)
                .lift(&ExpressionStatement::leading(value), BoundNames::Unbound)
                .temporaries()
                .len()
        }
    }

    #[test]
    fn keeps_a_temporary_of_a_statement_whose_value_ends_with_it() {
        assert_eq!(StatementFixture::owners("lent-to-a-call"), 0);
    }

    #[test]
    fn lifts_a_temporary_of_a_called_closure_in_a_statement() {
        assert_eq!(StatementFixture::owners("lent-to-a-closure"), 1);
    }

    #[test]
    fn lifts_a_temporary_of_a_binding_template_in_a_statement() {
        assert_eq!(StatementFixture::owners("lent-to-a-binding-template"), 1);
    }
}
