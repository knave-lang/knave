use super::ArgumentPositions;

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ClausePassing {
    pub dropped_borrows: ArgumentPositions,
    pub copied_operands: ArgumentPositions,
}
