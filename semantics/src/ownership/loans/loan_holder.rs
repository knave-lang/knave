use super::loan_names::LoanNames;
use crate::core::BindingId;

#[derive(Clone, Copy)]
pub enum LoanHolder {
    Value(BindingId),
    EarlierPass(BindingId),
    Call,
    Result,
}

impl LoanHolder {
    pub fn written(self, names: &LoanNames<'_>) -> String {
        match self {
            Self::Value(binding) => format!("held by `{}`", names.name(binding)),
            Self::EarlierPass(binding) => {
                format!("held by `{}` since an earlier pass", names.name(binding))
            }
            Self::Call => "passed to the call".to_string(),
            Self::Result => "returned".to_string(),
        }
    }

    pub fn value(self) -> Option<BindingId> {
        match self {
            Self::Value(binding) | Self::EarlierPass(binding) => Some(binding),
            Self::Call | Self::Result => None,
        }
    }
}
