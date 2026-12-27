use super::let_pointers::LetPointers;
use super::written_sites::WrittenSites;

#[derive(Default)]
pub(super) struct WrittenTypes {
    pub(super) sites: WrittenSites,
    pub(super) pointers: LetPointers,
}
