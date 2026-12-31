use super::SourceId;

#[derive(Default)]
pub struct SourceNumbering {
    first: SourceId,
}

impl SourceNumbering {
    pub fn set_apart() -> Self {
        Self {
            first: SourceId::default().set_apart(),
        }
    }

    pub(super) fn id_at(&self, position: usize) -> SourceId {
        self.first.advanced_by(position)
    }
}
