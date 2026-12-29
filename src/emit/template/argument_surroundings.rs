use crate::core::Piece;
use crate::emit::fragment::{Code, Precedence};
use crate::emit::operator::RustText;

pub struct ArgumentSurroundings<'t> {
    before: &'t str,
    after: &'t str,
}

impl<'t> ArgumentSurroundings<'t> {
    const POSTFIX_OPERATORS: [char; 4] = ['.', '[', '(', '?'];
    const SEPARATORS_BEFORE: [char; 3] = ['(', ',', '['];
    const INDEX_START: char = '[';
    const BLOCK_START: char = '{';

    pub fn at(pieces: &'t [Piece], position: usize) -> Self {
        let previous = position.checked_sub(1).and_then(|index| pieces.get(index));
        Self {
            before: Self::literal(previous).trim_end(),
            after: Self::literal(pieces.get(position + 1)).trim_start(),
        }
    }

    fn literal(piece: Option<&'t Piece>) -> &'t str {
        match piece {
            Some(Piece::Literal(literal)) => literal,
            _ => "",
        }
    }

    pub fn keep_whole(&self, argument: &Code) -> bool {
        self.isolate() || self.keep_atom(argument) || self.keep_prefix(argument)
    }

    fn isolate(&self) -> bool {
        self.before.ends_with(Self::SEPARATORS_BEFORE)
            && self.after.starts_with(RustText::ARGUMENT_ENDS)
    }

    fn keep_atom(&self, argument: &Code) -> bool {
        argument.is_atomic() && !self.index_a_block(argument)
    }

    fn index_a_block(&self, argument: &Code) -> bool {
        self.after.starts_with(Self::INDEX_START) && argument.text().starts_with(Self::BLOCK_START)
    }

    fn keep_prefix(&self, argument: &Code) -> bool {
        argument.precedence == Precedence::Prefix
            && !self.after.starts_with(Self::POSTFIX_OPERATORS)
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentSurroundings;
    use crate::core::{ParsedTemplate, Piece};
    use crate::emit::fragment::{Code, Precedence};

    struct SurroundingsFixture;

    impl SurroundingsFixture {
        fn keep_whole(template: &str, argument: &Code) -> bool {
            let parsed = ParsedTemplate::parse(template).expect("a valid template");
            let position = (parsed.pieces().iter())
                .position(|piece| matches!(piece, Piece::Placeholder { .. }))
                .expect("the template has an argument");
            ArgumentSurroundings::at(parsed.pieces(), position).keep_whole(argument)
        }
    }

    #[test]
    fn a_block_keeps_whole_unless_an_index_follows_it() {
        let block = Code::atom("{ owner = v; &owner }");
        for (template, keeps) in [
            ("{0}[0]", false),
            ("&{0} [0]", false),
            ("{0}.len()", true),
            ("{0}", true),
            ("f({0})[0]", true),
        ] {
            assert_eq!(
                SurroundingsFixture::keep_whole(template, &block),
                keeps,
                "{template}"
            );
        }
    }

    #[test]
    fn a_name_keeps_whole_before_an_index() {
        assert!(SurroundingsFixture::keep_whole("{0}[0]", &Code::atom("xs")));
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
    }
}
