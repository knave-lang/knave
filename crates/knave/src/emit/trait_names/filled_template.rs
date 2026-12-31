use crate::core::{ParsedTemplate, Piece};

pub(super) struct FilledTemplate;

impl FilledTemplate {
    pub const FILLED_PLACEHOLDER: &'static str = "_";

    pub fn text(template: &ParsedTemplate) -> String {
        let pieces = template.pieces().iter().map(|piece| match piece {
            Piece::Literal(text) => text.as_str(),
            _ => Self::FILLED_PLACEHOLDER,
        });
        pieces.collect()
    }
}
