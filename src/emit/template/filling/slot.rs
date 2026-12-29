use crate::core::Piece;
use crate::emit::fragment::{Code, Precedence};
use crate::emit::operator::RustText;
use crate::emit::template::binary_operation::BinaryOperation;

pub(super) struct Slot<'t> {
    pieces: &'t [Piece],
    position: usize,
}

impl<'t> Slot<'t> {
    const POSTFIX_OPERATORS: [char; 4] = ['.', '[', '(', '?'];
    const SEPARATORS_BEFORE: [char; 3] = ['(', ',', '['];

    pub(super) fn new(pieces: &'t [Piece], position: usize) -> Self {
        Self { pieces, position }
    }

    pub(super) fn argument(&self, argument: Code) -> Code {
        if self.keeps_whole(&argument) || self.keeps_operator(&argument) {
            argument
        } else {
            argument.parenthesized()
        }
    }

    pub(super) fn type_code(&self, code: Code) -> Code {
        if self.keeps_whole(&code) {
            code
        } else {
            code.parenthesized()
        }
    }

    fn keeps_whole(&self, code: &Code) -> bool {
        code.is_atomic() || self.is_isolated() || self.holds_prefix(code)
    }

    fn keeps_operator(&self, argument: &Code) -> bool {
        BinaryOperation::of(self.pieces)
            .is_some_and(|operation| operation.keeps_operator_of(argument, self.position))
    }

    fn is_isolated(&self) -> bool {
        let before = self
            .literal_before()
            .and_then(|text| text.trim_end().chars().last());
        let after = self
            .literal_after()
            .and_then(|text| text.trim_start().chars().next());
        before.is_some_and(|character| Self::SEPARATORS_BEFORE.contains(&character))
            && after.is_some_and(|character| RustText::ARGUMENT_ENDS.contains(&character))
    }

    fn holds_prefix(&self, code: &Code) -> bool {
        let followed_by_postfix = self
            .literal_after()
            .is_some_and(|text| text.trim_start().starts_with(Self::POSTFIX_OPERATORS));
        code.precedence == Precedence::Prefix && !followed_by_postfix
    }

    fn literal_before(&self) -> Option<&'t str> {
        self.literal_at(self.position.checked_sub(1)?)
    }

    fn literal_after(&self) -> Option<&'t str> {
        self.literal_at(self.position + 1)
    }

    fn literal_at(&self, position: usize) -> Option<&'t str> {
        match self.pieces.get(position)? {
            Piece::Literal(literal) => Some(literal),
            Piece::Placeholder { .. }
            | Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. }
            | Piece::FormatPlaceholder { .. } => None,
        }
    }
}
