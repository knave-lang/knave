use crate::core::BindingId;
use crate::types::Lifetime;

pub struct DeclaredLifetimes<'p> {
    pub written: &'p [BindingId],
    pub hides_one: bool,
}

impl DeclaredLifetimes<'_> {
    pub fn elided(&self) -> Lifetime {
        self.written
            .first()
            .map_or(Lifetime::Elided, |first| Lifetime::written(*first))
    }

    pub fn count(&self) -> usize {
        self.written.len().max(usize::from(self.hides_one))
    }
}

#[cfg(test)]
mod tests {
    use super::DeclaredLifetimes;
    use crate::core::BindingId;
    use crate::types::Lifetime;

    #[test]
    fn a_hidden_lifetime_counts_only_where_no_lifetime_is_written() {
        let written = [BindingId::from_index(1), BindingId::from_index(2)];
        let count = |written, hides_one| DeclaredLifetimes { written, hides_one }.count();
        assert_eq!(count(&[], false), 0);
        assert_eq!(count(&[], true), 1);
        assert_eq!(count(&written, true), 2);
    }

    #[test]
    fn an_elided_lifetime_is_the_first_written_one() {
        let first = BindingId::from_index(1);
        let elided = |written| {
            DeclaredLifetimes {
                written,
                hides_one: true,
            }
            .elided()
        };
        assert_eq!(elided(&[]), Lifetime::Elided);
        assert_eq!(
            elided(&[first, BindingId::from_index(2)]),
            Lifetime::written(first)
        );
    }
}
