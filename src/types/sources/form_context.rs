use super::{
    BindingSource, DeclarationSource, DeferralSource, FactSource, GenericSource, RecordSource,
    ReportSource, SchemeSource, ScopeSource, SubstitutionSource,
};
use crate::types::forms::{ChildTyping, ExpectedChildTyping, OperandTyping};

pub(in crate::types) trait FormContext:
    ChildTyping
    + ExpectedChildTyping
    + OperandTyping
    + BindingSource
    + DeclarationSource
    + DeferralSource
    + FactSource
    + GenericSource
    + RecordSource
    + ReportSource
    + SchemeSource
    + ScopeSource
    + SubstitutionSource
{
}

impl<C> FormContext for C where
    C: ChildTyping
        + ExpectedChildTyping
        + OperandTyping
        + BindingSource
        + DeclarationSource
        + DeferralSource
        + FactSource
        + GenericSource
        + RecordSource
        + ReportSource
        + SchemeSource
        + ScopeSource
        + SubstitutionSource
{
}
