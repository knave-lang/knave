use super::{BindingId, FieldLabel};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum LambdaOrigin {
    Written,
    FieldKeyword(FieldLabel),
    NamesFunction(BindingId),
}

impl LambdaOrigin {
    pub fn field_keyword(&self) -> Option<&FieldLabel> {
        match self {
            Self::Written | Self::NamesFunction(_) => None,
            Self::FieldKeyword(label) => Some(label),
        }
    }
}
