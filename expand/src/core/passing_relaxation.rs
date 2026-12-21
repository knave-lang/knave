#[derive(Clone, Copy)]
pub enum PassingRelaxation {
    Copied,
    CopiedSharedReference,
    SharedReference,
    Exact,
}
