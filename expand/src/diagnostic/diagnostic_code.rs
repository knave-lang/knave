use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct DiagnosticCode(pub(super) Cow<'static, str>);

impl DiagnosticCode {
    pub fn from_text(code: String) -> Self {
        Self(Cow::Owned(code))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
