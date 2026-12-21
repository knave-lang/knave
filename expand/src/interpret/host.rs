use super::host_group::Lent;

pub trait Host: Sized {
    fn lend<G: ?Sized + Lent<Self>, T>(
        &mut self,
        use_group: impl for<'f> FnOnce(&'f mut G::Facet<'f>) -> T,
    ) -> Option<T> {
        G::lend(self, use_group)
    }
}
