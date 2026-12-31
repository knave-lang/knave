use super::super::argument_start::ArgumentStart;
use super::super::operator::RustText;
use crate::core::Piece;

pub(super) struct PlacedText {
    written: String,
    placeholders: Vec<PlacedPlaceholder>,
}

pub(super) struct PlacedUse<'t> {
    pub(super) argument: usize,
    pub(super) filled: Option<ArgumentStart<'t>>,
}

struct PlacedPlaceholder {
    argument: usize,
    offset: usize,
}

impl PlacedText {
    const PLACED_VALUE: &'static str = "_";

    pub(super) fn of(pieces: &[Piece]) -> Self {
        let mut placed = Self {
            written: String::new(),
            placeholders: Vec::new(),
        };
        for piece in pieces {
            placed.place(piece);
        }
        placed
    }

    pub(super) fn uses(&self) -> impl Iterator<Item = PlacedUse<'_>> {
        let starts = RustText::new(&self.written).argument_starts(&self.offsets());
        (self.placeholders.iter().zip(starts)).map(|(placeholder, start)| PlacedUse {
            argument: placeholder.argument,
            filled: start.filter(|_| self.ends_an_argument(placeholder)),
        })
    }

    fn place(&mut self, piece: &Piece) {
        if let Piece::Placeholder { index, .. } = piece {
            self.placeholders.push(PlacedPlaceholder {
                argument: *index,
                offset: self.written.len(),
            });
        }
        self.written.push_str(match piece {
            Piece::Literal(text) => text,
            _ => Self::PLACED_VALUE,
        });
    }

    fn offsets(&self) -> Vec<usize> {
        (self.placeholders.iter())
            .map(|placeholder| placeholder.offset)
            .collect()
    }

    fn ends_an_argument(&self, placeholder: &PlacedPlaceholder) -> bool {
        self.written[placeholder.offset + Self::PLACED_VALUE.len()..]
            .trim_start()
            .starts_with(RustText::ARGUMENT_ENDS)
    }
}
