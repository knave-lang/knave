use super::fragment::{Code, Fragment};
use super::preceded_code::PrecededCode;

pub struct LiftedStatements {
    outer: Vec<Fragment>,
    enclosed: Vec<Fragment>,
}

impl LiftedStatements {
    pub fn new(outer: Vec<Fragment>, enclosed: Vec<Fragment>) -> Self {
        Self { outer, enclosed }
    }

    pub fn precede(self, code: Code) -> PrecededCode {
        PrecededCode::new(
            self.outer,
            PrecededCode::new(self.enclosed, code).into_body(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::LiftedStatements;
    use crate::emit::fragment::{Code, Fragment};

    struct StatementsFixture;

    impl StatementsFixture {
        fn around_a_call(outer: &[&str], enclosed: &[&str]) -> String {
            LiftedStatements::new(Self::fragments(outer), Self::fragments(enclosed))
                .precede(Code::atom("call();"))
                .into_statement()
                .text()
        }

        fn fragments(statements: &[&str]) -> Vec<Fragment> {
            (statements.iter())
                .map(|statement| Fragment::Text(statement.to_string()))
                .collect()
        }
    }

    #[test]
    fn leaves_a_statement_that_encloses_nothing_without_a_block() {
        assert_eq!(
            StatementsFixture::around_a_call(&["let owner;"], &[]),
            "let owner;call();"
        );
    }

    #[test]
    fn writes_an_outer_declaration_ahead_of_the_block() {
        let code = StatementsFixture::around_a_call(&["let owner;"], &["let y;"]);
        let (ahead, block) = code.split_once('{').expect("the statement has a block");
        assert_eq!(ahead.trim(), "let owner;");
        assert!(block.contains("let y;"));
        assert!(block.contains("call();"));
    }
}
