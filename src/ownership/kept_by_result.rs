use crate::core::BindingId;

#[derive(Clone)]
pub enum KeptByResult {
    Arguments {
        values: Vec<usize>,
        borrows: Vec<usize>,
    },
    ResultsOf(Vec<BindingId>),
}

impl Default for KeptByResult {
    fn default() -> Self {
        Self::of_values(Vec::new())
    }
}

impl KeptByResult {
    pub fn of_values(values: Vec<usize>) -> Self {
        Self::Arguments {
            values,
            borrows: Vec::new(),
        }
    }

    pub fn includes_argument(&self, position: usize) -> bool {
        matches!(self, Self::Arguments { values, .. } if values.contains(&position))
            || self.borrowed_arguments().contains(&position)
    }

    pub fn borrowed_arguments(&self) -> &[usize] {
        match self {
            Self::Arguments { borrows, .. } => borrows,
            Self::ResultsOf(_) => &[],
        }
    }

    pub fn traced_closures(&self) -> &[BindingId] {
        match self {
            Self::ResultsOf(closures) => closures,
            Self::Arguments { .. } => &[],
        }
    }
}
