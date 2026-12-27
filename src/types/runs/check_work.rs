#[derive(Clone, Copy, Default)]
pub struct CheckWork {
    pub rounds: usize,
    pub inferred_expressions: usize,
    pub type_text_walks: usize,
}

impl CheckWork {
    pub(in crate::types) fn with_another_round(self) -> Self {
        Self {
            rounds: self.rounds + 1,
            ..self
        }
    }
}
