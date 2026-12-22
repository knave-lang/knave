#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ArgumentPositions {
    positions: Vec<usize>,
}

impl ArgumentPositions {
    pub fn new(positions: Vec<usize>) -> Self {
        Self { positions }
    }

    pub fn holds(&self, argument: usize) -> bool {
        self.positions.contains(&argument)
    }

    pub fn arguments(&self) -> impl Iterator<Item = usize> + '_ {
        self.positions.iter().copied()
    }
}
