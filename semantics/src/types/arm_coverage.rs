#[derive(Clone, Debug, Default)]
pub struct ArmCoverage {
    pub exhaustive_without_guards: bool,
    pub unreachable_positions: Vec<usize>,
}
