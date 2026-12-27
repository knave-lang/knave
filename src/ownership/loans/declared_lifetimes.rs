use crate::core::BindingId;
use crate::types::Lifetime;

pub struct DeclaredLifetimes<'p> {
    written: &'p [BindingId],
}

impl<'p> DeclaredLifetimes<'p> {
    pub fn new(written: &'p [BindingId]) -> Self {
        Self { written }
    }

    pub fn count(&self) -> usize {
        self.written.len()
    }

    pub fn elided(&self) -> Lifetime {
        self.written
            .first()
            .map_or(Lifetime::Elided, |first| Lifetime::written(*first))
    }
}

#[cfg(test)]
mod tests {
    use super::DeclaredLifetimes;
    use crate::core::BindingId;
    use crate::types::Lifetime;

    #[test]
    fn an_elided_lifetime_is_the_first_written_one() {
        let first = BindingId::from_index(1);
        let elided = |written| DeclaredLifetimes::new(written).elided();
        assert_eq!(elided(&[]), Lifetime::Elided);
        assert_eq!(
            elided(&[first, BindingId::from_index(2)]),
            Lifetime::written(first)
        );
    }
}
