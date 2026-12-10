use std::fmt;

use super::display::{TextSpelling, TypeDisplay};
use super::ty::{Scheme, Type};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastedType(String);

impl PastedType {
    const HOLE: &'static str = "_";

    pub fn of(display: &TypeDisplay<'_>, pasted: &Type) -> Self {
        Self(display.with_text(TextSpelling::Representation).show(pasted))
    }

    pub fn of_scheme(display: &TypeDisplay<'_>, pasted: &Scheme) -> Self {
        Self(
            display
                .with_text(TextSpelling::Representation)
                .scheme(pasted),
        )
    }

    pub fn function(parameters: &[PastedType], result: &PastedType) -> Self {
        let parameters: Vec<&str> = parameters.iter().map(PastedType::as_str).collect();
        Self(format!("(fn ({}) {result})", parameters.join(" ")))
    }

    pub fn signature_with_only_parameter(&self, parameter_count: usize, position: usize) -> Self {
        let hole = Self(Self::HOLE.to_string());
        let mut parameters = vec![hole.clone(); parameter_count];
        if let Some(parameter) = parameters.get_mut(position) {
            parameter.clone_from(self);
        }
        Self::function(&parameters, &hole)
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
