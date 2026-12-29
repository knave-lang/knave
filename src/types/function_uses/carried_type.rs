use super::type_carrier::TypeCarrier;
use crate::source::Span;
use crate::types::ty::Type;

#[derive(Clone)]
pub(in crate::types) struct CarriedType {
    pub(in crate::types) carrier: TypeCarrier,
    pub(in crate::types) place: Span,
    pub(in crate::types) whole: Type,
}
