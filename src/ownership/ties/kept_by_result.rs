use crate::core::BindingId;
use crate::types::TemplateTies;

pub enum KeptByResult {
    Arguments(TemplateTies),
    ResultsOf(Vec<BindingId>),
}

impl KeptByResult {
    pub fn argument_ties(&self) -> Option<&TemplateTies> {
        match self {
            Self::Arguments(ties) => Some(ties),
            Self::ResultsOf(_) => None,
        }
    }

    pub fn traced_closures(&self) -> &[BindingId] {
        match self {
            Self::ResultsOf(closures) => closures,
            Self::Arguments(_) => &[],
        }
    }
}
