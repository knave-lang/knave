use super::{
    BindingAccess, DeclarationAccess, DeferralAccess, FactAccess, GenericAccess, RecordAccess,
    ReportAccess, SchemeAccess, ScopeAccess, SubstitutionAccess,
};
use crate::types::forms::{ChildTyping, ExpectedChildTyping, OperandTyping};

pub(in crate::types) trait FormContext:
    ChildTyping
    + ExpectedChildTyping
    + OperandTyping
    + BindingAccess
    + DeclarationAccess
    + DeferralAccess
    + FactAccess
    + GenericAccess
    + RecordAccess
    + ReportAccess
    + SchemeAccess
    + ScopeAccess
    + SubstitutionAccess
{
}

impl<C> FormContext for C where
    C: ChildTyping
        + ExpectedChildTyping
        + OperandTyping
        + BindingAccess
        + DeclarationAccess
        + DeferralAccess
        + FactAccess
        + GenericAccess
        + RecordAccess
        + ReportAccess
        + SchemeAccess
        + ScopeAccess
        + SubstitutionAccess
{
}
