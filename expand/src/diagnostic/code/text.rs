use std::borrow::Cow;

use super::DiagnosticCode;

impl DiagnosticCode {
    pub fn from_text(code: String) -> Self {
        Self(Cow::Owned(code))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
