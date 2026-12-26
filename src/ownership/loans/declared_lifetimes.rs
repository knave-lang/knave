use crate::core::BindingId;
use crate::types::Lifetime;

pub struct DeclaredLifetimes<'p> {
    pub written: &'p [BindingId],
}

impl DeclaredLifetimes<'_> {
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
        let elided = |written| DeclaredLifetimes { written }.elided();
        assert_eq!(elided(&[]), Lifetime::Elided);
        assert_eq!(
            elided(&[first, BindingId::from_index(2)]),
            Lifetime::written(first)
        );
    }
}
