use crate::core::Piece;

pub(super) struct TemplateText<'t> {
    pieces: &'t [Piece],
}

impl<'t> TemplateText<'t> {
    const AUTOREF_PLACES: [char; 2] = ['.', '['];
    const ASSIGNMENTS: [&'static str; 6] = ["=", "+=", "-=", "*=", "/=", "%="];
    const EQUALITY: &'static str = "==";

    pub(super) fn new(pieces: &'t [Piece]) -> Self {
        Self { pieces }
    }

    pub(super) fn autorefs_argument(&self, position: usize) -> bool {
        self.pieces
            .iter()
            .enumerate()
            .filter(|(_, piece)| {
                matches!(piece, Piece::Placeholder { index, .. } if *index == position)
            })
            .all(|(at, _)| match self.pieces.get(at + 1) {
                Some(Piece::Literal(after)) => Self::places(after.trim_start()),
                _ => false,
            })
    }

    fn places(after: &str) -> bool {
        after.starts_with(Self::AUTOREF_PLACES) || Self::assigns(after)
    }

    fn assigns(after: &str) -> bool {
        !after.starts_with(Self::EQUALITY)
            && Self::ASSIGNMENTS
                .iter()
                .any(|operator| after.starts_with(operator))
    }
}
