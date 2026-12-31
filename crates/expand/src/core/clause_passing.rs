use super::ArgumentPositions;

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ClausePassing {
    pub dropped_borrows: ArgumentPositions,
    pub new_operands: ArgumentPositions,
    pub dropped_operands: ArgumentPositions,
}

impl ClausePassing {
    pub fn is_exact(&self) -> bool {
        [
            &self.dropped_borrows,
            &self.new_operands,
            &self.dropped_operands,
        ]
        .into_iter()
        .all(|changed| changed.arguments().next().is_none())
    }
}
