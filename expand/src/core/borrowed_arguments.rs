use std::collections::BTreeMap;

use super::access::Access;
use super::piece::Piece;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BorrowedArguments(Vec<usize>);

impl BorrowedArguments {
    pub(super) fn of(pieces: &[Piece]) -> Self {
        let mut only_borrowed: BTreeMap<usize, bool> = BTreeMap::new();
        for (argument, access) in pieces.iter().filter_map(Piece::argument_access) {
            *only_borrowed.entry(argument).or_insert(true) &= access == Access::Borrowed;
        }
        let borrowed = only_borrowed
            .into_iter()
            .filter_map(|(argument, borrowed)| borrowed.then_some(argument));
        Self(borrowed.collect())
    }

    pub fn contains(&self, argument: usize) -> bool {
        self.0.binary_search(&argument).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use crate::core::ParsedTemplate;

    #[test]
    fn an_argument_is_borrowed_only_when_every_use_is_marked() {
        let parsed =
            ParsedTemplate::parse("{&0} {1} {&1} {&2} {&2} {3}").expect("a valid template");
        let borrowed = parsed.borrowed_arguments();
        assert!(borrowed.contains(0) && borrowed.contains(2));
        assert!(!borrowed.contains(1) && !borrowed.contains(3) && !borrowed.contains(4));
    }

    #[test]
    fn a_template_rebuilt_without_a_written_borrow_no_longer_borrows_it() {
        let parsed = ParsedTemplate::parse("&{&0}").expect("a valid template");
        assert!(parsed.borrowed_arguments().contains(0));
        assert!(
            !parsed
                .without_written_borrow(0)
                .borrowed_arguments()
                .contains(0)
        );
    }
}
