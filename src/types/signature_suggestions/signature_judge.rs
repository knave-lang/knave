use super::suggested_scheme::SuggestedScheme;
use crate::core::BindingId;

pub(in crate::types) trait SignatureJudge {
    fn refuses(&self, function: BindingId, suggested: &SuggestedScheme) -> bool;
}

pub(in crate::types) struct UntriedSignatures;

impl SignatureJudge for UntriedSignatures {
    fn refuses(&self, _: BindingId, _: &SuggestedScheme) -> bool {
        false
    }
}
