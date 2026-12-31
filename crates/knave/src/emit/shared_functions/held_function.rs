use crate::emit::written_values::FunctionSource;

#[derive(Clone)]
pub(super) struct HeldFunction {
    place: Vec<usize>,
    source: FunctionSource,
    is_pointer: bool,
}

impl HeldFunction {
    pub(super) fn bare(source: FunctionSource) -> Self {
        Self {
            place: Vec::new(),
            source,
            is_pointer: false,
        }
    }

    pub(super) fn into_pointer(self) -> Self {
        Self {
            is_pointer: true,
            ..self
        }
    }

    pub(super) fn is_pointer(&self) -> bool {
        self.is_pointer
    }

    pub(super) fn place(&self) -> &[usize] {
        &self.place
    }

    pub(super) fn moved_to(self, place: Vec<usize>) -> Self {
        Self { place, ..self }
    }

    pub(super) fn clashes_with(&self, other: &Self) -> bool {
        self.place == other.place && self.source != other.source
    }
}
