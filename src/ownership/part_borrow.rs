#[derive(Clone, Copy)]
pub enum PartBorrow {
    Shared,
    SharedWithClones,
    Mutable,
}
