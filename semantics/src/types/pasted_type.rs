mod suggested_type;

use std::fmt;

use crate::core::{ClosureKind, ReferenceKind};

pub use suggested_type::SuggestedType;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastedType(String);

impl PastedType {
    pub(super) fn new(text: String) -> Self {
        Self(text)
    }

    pub fn hole() -> Self {
        Self("_".to_owned())
    }

    pub fn borrowed(&self, kind: ReferenceKind) -> Self {
        Self(format!("({} {self})", kind.keyword()))
    }

    pub fn function(kind: ClosureKind, parameters: &[Self], result: &Self) -> Self {
        let parameters: Vec<&str> = parameters.iter().map(Self::as_str).collect();
        Self(format!(
            "({} ({}) {result})",
            kind.name(),
            parameters.join(" ")
        ))
    }

    pub fn signature_with_only_parameter(&self, parameter_count: usize, position: usize) -> Self {
        let hole = Self::hole();
        let mut parameters = vec![hole.clone(); parameter_count];
        if let Some(parameter) = parameters.get_mut(position) {
            parameter.clone_from(self);
        }
        Self::function(ClosureKind::Fn, &parameters, &hole)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PastedType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
