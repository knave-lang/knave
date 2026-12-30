use super::preceded_code::PrecededCode;
use crate::emit::fragment::Code;

pub(in crate::emit::template) enum Substitution {
    Inline(Vec<Code>),
    Bind(Vec<PrecededCode>),
}
