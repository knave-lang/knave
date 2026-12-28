use crate::core::{Access, Piece};

pub(super) struct TemplateText<'t> {
    pieces: &'t [Piece],
}

impl<'t> TemplateText<'t> {
    const AUTOREF_PLACES: [char; 2] = ['.', '['];
    const ASSIGNMENTS: [&'static str; 6] = ["=", "+=", "-=", "*=", "/=", "%="];
    const EQUALITY: &'static str = "==";
    const BORROWS: [&'static str; 2] = ["&", "&mut"];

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

    pub(super) fn borrows_argument(&self, position: usize) -> bool {
        self.autorefs_argument(position) || self.writes_a_borrow_of(position)
    }

    fn writes_a_borrow_of(&self, position: usize) -> bool {
        (self.pieces.iter().enumerate()).any(|(at, piece)| match piece {
            Piece::Placeholder { index, access, .. } if *index == position => {
                *access == Access::Borrowed || self.follows_a_borrow(at)
            }
            _ => false,
        })
    }

    fn follows_a_borrow(&self, at: usize) -> bool {
        match at.checked_sub(1).map(|before| &self.pieces[before]) {
            Some(Piece::Literal(before)) => {
                (Self::BORROWS.iter()).any(|borrow| before.trim_end().ends_with(borrow))
            }
            _ => false,
        }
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
