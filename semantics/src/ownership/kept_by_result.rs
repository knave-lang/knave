use crate::core::BindingId;

pub enum KeptByResult {
    Arguments(Vec<usize>),
    ResultsOf(Vec<BindingId>),
}

impl KeptByResult {
    pub fn includes_argument(&self, position: usize) -> bool {
        matches!(self, Self::Arguments(positions) if positions.contains(&position))
    }

    pub fn traced_closures(&self) -> &[BindingId] {
        match self {
            Self::ResultsOf(closures) => closures,
            Self::Arguments(_) => &[],
        }
    }
}
