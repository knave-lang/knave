use crate::core::Piece;
use crate::emit::operator::RustText;

pub(super) struct WrittenPieces {
    pieces: Vec<Piece>,
}

impl WrittenPieces {
    const DEREFERENCE: char = '*';

    pub(super) fn naming_places(pieces: &[Piece], places: &[bool]) -> Self {
        let mut pieces = pieces.to_vec();
        for position in 1..pieces.len() {
            if Self::holds_place(&pieces[position], places)
                && let Piece::Literal(literal) = &mut pieces[position - 1]
                && literal.ends_with(Self::DEREFERENCE)
            {
                literal.pop();
            }
        }
        Self { pieces }
    }

    fn holds_place(piece: &Piece, places: &[bool]) -> bool {
        matches!(piece, Piece::Placeholder { index, .. } if places.get(*index) == Some(&true))
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Piece> {
        self.pieces.iter()
    }

    pub(super) fn is_outside_delimiters(&self, position: usize) -> bool {
        let preceding: String = self.pieces[..position]
            .iter()
            .filter_map(Self::literal)
            .collect();
        RustText::new(&preceding).closes_every_delimiter()
    }

    fn literal(piece: &Piece) -> Option<&str> {
        match piece {
            Piece::Literal(literal) => Some(literal),
            Piece::Placeholder { .. }
            | Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. }
            | Piece::FormatPlaceholder { .. } => None,
        }
    }
}
