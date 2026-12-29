use std::collections::BTreeMap;

use super::piece::Piece;
use super::template_point::TemplatePoint;

#[derive(Default)]
struct Edit {
    replaced_length: usize,
    text: String,
}

pub(super) struct TemplateEdits<'t> {
    pieces: &'t [Piece],
    edits: BTreeMap<TemplatePoint, Edit>,
}

impl<'t> TemplateEdits<'t> {
    pub fn new(pieces: &'t [Piece]) -> Self {
        Self {
            pieces,
            edits: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, point: TemplatePoint, text: &str) {
        self.edits.entry(point).or_default().text.push_str(text);
    }

    pub fn replace_before(&mut self, point: TemplatePoint, replaced_length: usize, text: &str) {
        let edit = Edit {
            replaced_length,
            text: text.to_string(),
        };
        self.edits.insert(point, edit);
    }

    pub fn text(&self) -> String {
        let pieces = self.pieces.iter().enumerate();
        let mut text: String = pieces
            .map(|(position, piece)| self.piece_text(position, piece))
            .collect();
        text.push_str(&self.inserted_at(TemplatePoint::at_start_of(self.pieces.len())));
        text
    }

    fn piece_text(&self, position: usize, piece: &Piece) -> String {
        let Piece::Literal(literal) = piece else {
            let inserted = self.inserted_at(TemplatePoint::at_start_of(position));
            return inserted + &piece.written();
        };
        self.edited_literal(position, literal)
    }

    fn edited_literal(&self, position: usize, literal: &str) -> String {
        let mut written = String::new();
        let mut copied = 0;
        let piece = TemplatePoint::at_start_of(position)..TemplatePoint::at_start_of(position + 1);
        for (point, edit) in self.edits.range(piece) {
            written.push_str(&literal[copied..point.offset - edit.replaced_length]);
            written.push_str(&edit.text);
            copied = point.offset;
        }
        written.push_str(&literal[copied..]);
        Piece::Literal(written).written()
    }

    fn inserted_at(&self, point: TemplatePoint) -> String {
        let inserted = self
            .edits
            .get(&point)
            .map(|edit| edit.text.clone())
            .unwrap_or_default();
        Piece::Literal(inserted).written()
    }
}
