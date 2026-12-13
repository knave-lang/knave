use std::rc::Rc;

use super::derive_candidate::DeriveCandidate;
use crate::types::ty::Type;

pub(in crate::types) struct BlockedDerive {
    pub(in crate::types) candidate: DeriveCandidate,
    pub(in crate::types) field: Rc<str>,
    pub(in crate::types) ty: Type,
}
