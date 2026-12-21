use super::Lent;

pub trait Host: Sized {
    fn lend<G: ?Sized + Lent<Self>, T>(
        &mut self,
        use_group: impl FnOnce(&mut G::Facet<'_>) -> T,
    ) -> Option<T> {
        G::lend(self, use_group)
    }
}
