pub trait HostGroup {
    type Facet<'f>: ?Sized;
}

pub trait Lent<H>: HostGroup {
    fn lend<T>(_host: &mut H, _use_group: impl FnOnce(&mut Self::Facet<'_>) -> T) -> Option<T> {
        None
    }
}
