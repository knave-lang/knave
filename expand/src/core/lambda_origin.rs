use super::{FieldLabel, NamedFunction};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum LambdaOrigin {
    Written,
    FieldKeyword(FieldLabel),
    NamesFunction(NamedFunction),
}

impl LambdaOrigin {
    pub fn field_keyword(&self) -> Option<&FieldLabel> {
        match self {
            Self::Written | Self::NamesFunction(_) => None,
            Self::FieldKeyword(label) => Some(label),
        }
    }
}
