use crate::types::ty::Bound;

pub(in crate::types) enum BoundProof {
    Proven,
    Unproven(Bound),
}
