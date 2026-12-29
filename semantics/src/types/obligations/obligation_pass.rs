#[derive(Clone, Copy)]
pub(in crate::types) enum ObligationPass {
    Deferring,
    Final,
}
