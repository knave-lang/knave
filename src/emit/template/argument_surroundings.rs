use super::text::{RustText, StatementStart};
use crate::core::Piece;
use crate::emit::fragment::{Code, Precedence};

pub struct ArgumentSurroundings<'t> {
    before: &'t str,
    after: &'t str,
}

impl<'t> ArgumentSurroundings<'t> {
    const POSTFIX_OPERATORS: [char; 4] = ['.', '[', '(', '?'];
    const SEPARATORS_BEFORE: [char; 3] = ['(', ',', '['];

    pub fn at(pieces: &'t [Piece], position: usize) -> Self {
        let previous = position.checked_sub(1).and_then(|index| pieces.get(index));
        Self {
            before: Self::literal(previous),
            after: Self::literal(pieces.get(position + 1)),
        }
    }

    fn literal(piece: Option<&'t Piece>) -> &'t str {
        match piece {
            Some(Piece::Literal(literal)) => literal,
            _ => "",
        }
    }

    pub fn keep_whole(&self, argument: &Code) -> bool {
        self.isolate() || argument.is_atomic() || self.keep_prefix(argument)
    }

    pub fn place(&self, argument: Code) -> Code {
        if StatementStart::follows(self.before) {
            StatementStart::new(argument)
                .continued_by(self.after)
                .into_code()
        } else {
            argument
        }
    }

    fn isolate(&self) -> bool {
        (self.before.trim_end()).ends_with(Self::SEPARATORS_BEFORE)
            && (self.after.trim_start()).starts_with(RustText::ARGUMENT_ENDS)
    }

    fn keep_prefix(&self, argument: &Code) -> bool {
        argument.precedence == Precedence::Prefix
            && !(self.after.trim_start()).starts_with(Self::POSTFIX_OPERATORS)
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentSurroundings;
    use crate::core::{ParsedTemplate, Piece, TextOrigin};
    use crate::emit::fragment::{Code, Precedence};
    use crate::emit::template::OwnerBlock;

    struct SurroundingsFixture;

    impl SurroundingsFixture {
        fn keep_whole(template: &str, argument: &Code) -> bool {
            Self::of(template, |surroundings| surroundings.keep_whole(argument))
        }

        fn placed(template: &str, argument: &Code) -> String {
            Self::of(template, |surroundings| {
                surroundings.place(argument.clone()).text()
            })
        }

        fn owner_block() -> Code {
            OwnerBlock::marked(Code::atom("{ &v }"), TextOrigin::OwnerBlock)
        }

        fn of<T>(template: &str, answer: impl Fn(ArgumentSurroundings<'_>) -> T) -> T {
            let parsed = ParsedTemplate::parse(template).expect("a valid template");
            let position = (parsed.pieces().iter())
                .position(|piece| matches!(piece, Piece::Placeholder { .. }))
                .expect("the template has an argument");
            answer(ArgumentSurroundings::at(parsed.pieces(), position))
        }
    }

    #[test]
    fn an_atom_keeps_whole_before_an_index() {
        for atom in ["xs", "{ owner = v; &owner }"] {
            assert!(SurroundingsFixture::keep_whole("{0}[0]", &Code::atom(atom)));
        }
    }

    #[test]
    fn an_owner_block_that_starts_a_statement_before_an_index_gets_parentheses() {
        let block = SurroundingsFixture::owner_block();
        for template in ["{{ {0}[0] }}", "{{ f(); &{0} [0] }}"] {
            assert_eq!(SurroundingsFixture::placed(template, &block), "({ &v })");
        }
        assert_eq!(
            SurroundingsFixture::placed("{{ {0}.len() }}", &OwnerBlock::indexed()),
            "({ &v })[0]"
        );
    }

    #[test]
    fn an_owner_block_elsewhere_gets_no_parentheses() {
        let block = SurroundingsFixture::owner_block();
        for template in ["{0}[0]", "&{0}[0]", "f({0}[0])", "{{ {0}.len() }}"] {
            assert_eq!(SurroundingsFixture::placed(template, &block), "{ &v }");
        }
    }

    #[test]
    fn a_block_of_the_program_gets_no_parentheses() {
        let block = Code::atom("{ &v }");
        assert_eq!(
            SurroundingsFixture::placed("{{ {0}[0] }}", &block),
            "{ &v }"
        );
    }

    #[test]
    fn a_prefix_keeps_whole_unless_a_postfix_operator_follows_it() {
        let dereference = Code::with("*r", Precedence::Prefix);
        assert!(SurroundingsFixture::keep_whole("{0} + 1", &dereference));
        assert!(!SurroundingsFixture::keep_whole(
            "{0} .trim()",
            &dereference
        ));
    }

    #[test]
    fn an_operation_keeps_whole_only_between_separators() {
        let sum = Code::with("a + b", Precedence::Operator);
        assert!(SurroundingsFixture::keep_whole("f( {0} )", &sum));
        assert!(!SurroundingsFixture::keep_whole("f({0} * 2)", &sum));
        assert!(!SurroundingsFixture::keep_whole("2 * {0}", &sum));
        assert!(!SurroundingsFixture::keep_whole("(2 * {0})", &sum));
    }
}
