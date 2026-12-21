use super::FieldLabel;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum LambdaOrigin {
    Written,
    FieldKeyword(FieldLabel),
}

impl LambdaOrigin {
    pub fn field_keyword(&self) -> Option<&FieldLabel> {
        match self {
            Self::Written => None,
            Self::FieldKeyword(label) => Some(label),
        }
    }
}
