use std::ops::{Deref, DerefMut};

use crate::scope::Scope;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ListForm<Item> {
    items: Vec<Item>,
    #[serde(skip)]
    writer: ListWriter,
}

#[derive(Clone, Copy, Debug, Default)]
enum ListWriter {
    #[default]
    Unclaimed,
    Source,
    Expansion(Scope),
}

impl<Item> ListForm<Item> {
    pub(super) fn written_in_source(items: Vec<Item>) -> Self {
        Self {
            items,
            writer: ListWriter::Source,
        }
    }

    pub(super) fn claim(&mut self, expansion: Scope) {
        if matches!(self.writer, ListWriter::Unclaimed) {
            self.writer = ListWriter::Expansion(expansion);
        }
    }

    pub(super) fn disclaim(&mut self) {
        self.writer = ListWriter::Unclaimed;
    }

    pub(super) fn writing_expansion(&self) -> Option<Scope> {
        match self.writer {
            ListWriter::Expansion(expansion) => Some(expansion),
            ListWriter::Unclaimed | ListWriter::Source => None,
        }
    }
}

impl<Item> From<Vec<Item>> for ListForm<Item> {
    fn from(items: Vec<Item>) -> Self {
        Self {
            items,
            writer: ListWriter::Unclaimed,
        }
    }
}

impl<Item> FromIterator<Item> for ListForm<Item> {
    fn from_iter<Items: IntoIterator<Item = Item>>(items: Items) -> Self {
        Self::from(Vec::from_iter(items))
    }
}

impl<Item> Deref for ListForm<Item> {
    type Target = Vec<Item>;

    fn deref(&self) -> &Vec<Item> {
        &self.items
    }
}

impl<Item> DerefMut for ListForm<Item> {
    fn deref_mut(&mut self) -> &mut Vec<Item> {
        &mut self.items
    }
}

#[cfg(test)]
mod tests {
    use super::ListForm;
    use crate::reader::Form;
    use crate::scope::{Scope, ScopeKind, Scopes};

    struct ClaimFixture {
        first: Scope,
        second: Scope,
    }

    impl ClaimFixture {
        fn new() -> Self {
            let mut scopes = Scopes::default();
            Self {
                first: scopes.fresh(ScopeKind::Introduction),
                second: scopes.fresh(ScopeKind::Introduction),
            }
        }
    }

    #[test]
    fn a_built_list_belongs_to_the_first_expansion_that_claims_it() {
        let expansions = ClaimFixture::new();
        let mut built = ListForm::from(Vec::<Form>::new());
        built.claim(expansions.first);
        built.claim(expansions.second);
        assert_eq!(built.writing_expansion(), Some(expansions.first));
    }

    #[test]
    fn no_expansion_claims_a_list_of_the_source() {
        let mut read = ListForm::written_in_source(Vec::<Form>::new());
        read.claim(ClaimFixture::new().first);
        assert_eq!(read.writing_expansion(), None);
    }

    #[test]
    fn a_disclaimed_list_can_be_claimed_again() {
        let expansions = ClaimFixture::new();
        let mut quoted = ListForm::written_in_source(Vec::<Form>::new());
        quoted.disclaim();
        quoted.claim(expansions.second);
        assert_eq!(quoted.writing_expansion(), Some(expansions.second));
    }
}
