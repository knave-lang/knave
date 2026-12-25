use crate::core::BindingId;
use crate::types::TemplateTies;

pub enum KeptByResult {
    Arguments(Option<TemplateTies>),
    ResultsOf(Vec<BindingId>),
}

impl KeptByResult {
    pub fn argument_ties(&self) -> Option<&TemplateTies> {
        match self {
            Self::Arguments(ties) => ties.as_ref(),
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
