#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TemplatePoint {
    pub piece: usize,
    pub offset: usize,
}

impl TemplatePoint {
    pub fn at_start_of(piece: usize) -> Self {
        Self { piece, offset: 0 }
    }
}
