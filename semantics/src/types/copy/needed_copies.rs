use super::inferred_copies::InferredCopies;

#[derive(Clone, Debug, Default)]
pub struct NeededCopies {
    pub repeated: InferredCopies,
    pub beside_writes: InferredCopies,
}

impl NeededCopies {
    pub fn new(repeated: InferredCopies, beside_writes: InferredCopies) -> Self {
        Self {
            repeated,
            beside_writes,
        }
    }
}
