#[cfg(test)]
use std::cell::Cell;
use std::cell::RefCell;

use rustc_hash::FxHashMap;

use super::constructor::Constructor;
use super::constructor_catalog::ConstructorCatalog;
use super::missing_cases::MissingCases;
use super::pattern_matrix::PatternMatrix;
use super::witness::Witness;
use crate::types::Type;

type SearchedColumns = (PatternMatrix, Vec<Type>);

pub(super) struct MissingCaseSearch<'c, 'a> {
    catalog: &'c ConstructorCatalog<'a>,
    searched: RefCell<FxHashMap<SearchedColumns, MissingCases>>,
    #[cfg(test)]
    visited_matrices: Cell<usize>,
}

impl<'c, 'a> MissingCaseSearch<'c, 'a> {
    pub(super) fn new(catalog: &'c ConstructorCatalog<'a>) -> Self {
        Self {
            catalog,
            searched: RefCell::default(),
            #[cfg(test)]
            visited_matrices: Cell::new(0),
        }
    }

    pub(super) fn missing_cases(&self, matrix: &PatternMatrix, types: &[Type]) -> MissingCases {
        let columns = (matrix.clone(), types.to_vec());
        let earlier = self.searched.borrow().get(&columns).cloned();
        earlier.unwrap_or_else(|| {
            let cases = self.searched_cases(matrix, types);
            self.searched.borrow_mut().insert(columns, cases.clone());
            cases
        })
    }

    #[cfg(test)]
    pub(super) fn visited_matrices(&self) -> usize {
        self.visited_matrices.get()
    }

    fn searched_cases(&self, matrix: &PatternMatrix, types: &[Type]) -> MissingCases {
        #[cfg(test)]
        self.visited_matrices.set(self.visited_matrices.get() + 1);
        self.settled_cases(matrix, types)
            .unwrap_or_else(|| self.column_cases(matrix, types))
    }

    fn settled_cases(&self, matrix: &PatternMatrix, types: &[Type]) -> Option<MissingCases> {
        if matrix.is_empty() {
            return Some(MissingCases::single(vec![Witness::Wild; types.len()]));
        }
        (types.is_empty() || matrix.has_wild_row()).then(MissingCases::default)
    }

    fn column_cases(&self, matrix: &PatternMatrix, types: &[Type]) -> MissingCases {
        let constructors = self.catalog.constructors(&types[0]).unwrap_or_default();
        if !constructors
            .iter()
            .any(|constructor| matrix.heads_name(constructor.tag()))
        {
            return self.default_cases(matrix, types).prefixed(&Witness::Wild);
        }
        let defaults = if constructors
            .iter()
            .all(|constructor| matrix.heads_name(constructor.tag()))
        {
            MissingCases::default()
        } else {
            self.default_cases(matrix, types)
        };
        constructors
            .iter()
            .map(|constructor| {
                if matrix.heads_name(constructor.tag()) {
                    self.constructor_cases(matrix, types, constructor)
                } else {
                    defaults.prefixed(&Self::with_wild_arguments(constructor))
                }
            })
            .collect()
    }

    fn constructor_cases(
        &self,
        matrix: &PatternMatrix,
        types: &[Type],
        constructor: &Constructor,
    ) -> MissingCases {
        let columns = constructor.columns_with(&types[1..]);
        self.missing_cases(&matrix.specialize(constructor), &columns)
            .built_by(constructor)
    }

    fn default_cases(&self, matrix: &PatternMatrix, types: &[Type]) -> MissingCases {
        self.missing_cases(&matrix.default_rows(), &types[1..])
    }

    fn with_wild_arguments(constructor: &Constructor) -> Witness {
        Witness::built_by(constructor, &vec![Witness::Wild; constructor.arity()])
    }
}

#[cfg(test)]
mod tests {
    use crate::types::coverage::cover_pattern::CoverPattern;
    use crate::types::coverage::missing_cases::MissingCases;
    use crate::types::coverage::search_fixture::SearchFixture;
    use crate::types::coverage::witness::Witness;

    const MOST_MATRICES_FOR_WIDE_ARMS: usize = 100;
    const MOST_MATRICES_FOR_FLAG_ARMS: usize = 250;

    #[test]
    fn an_exhaustive_match_misses_no_case() {
        let fixture = SearchFixture::new();
        let cases = fixture.missing_cases(SearchFixture::twin_arms(), SearchFixture::twin_type());
        assert_eq!(cases.count(), 0);
    }

    #[test]
    fn a_missing_variant_is_listed_as_its_case() {
        let fixture = SearchFixture::new();
        let mut arms = SearchFixture::chain_arms();
        arms.remove(0);
        let cases = fixture.missing_cases(arms, SearchFixture::chain_type());
        assert_eq!(cases.count(), 1);
        assert!(matches!(
            cases.shown()[0].as_slice(),
            [Witness::Variant { index: 1, arguments, .. }] if arguments.is_empty()
        ));
    }

    #[test]
    fn each_missing_case_is_one_value_of_the_scrutinee() {
        let fixture = SearchFixture::new();
        let wild = CoverPattern::wild;
        let arms = vec![SearchFixture::twin(SearchFixture::side(0), wild(), wild())];
        let cases = fixture.missing_cases(arms, SearchFixture::twin_type());
        assert!(cases.count() > 0);
        assert!(cases.shown().iter().all(|row| row.len() == 1));
        assert!(
            cases
                .shown()
                .iter()
                .all(|row| matches!(row[0], Witness::Struct { .. }))
        );
    }

    #[test]
    fn fields_of_one_recursive_type_miss_one_case_together() {
        let fixture = SearchFixture::new();
        let cases = fixture.missing_cases(SearchFixture::wide_arms(), SearchFixture::wide_type());
        assert_eq!(cases.count(), 1);
        assert!(
            matches!(cases.shown()[0].as_slice(), [Witness::Struct { arguments, .. }] if arguments.len() == 8)
        );
    }

    #[test]
    fn a_match_without_arms_misses_every_value() {
        let fixture = SearchFixture::new();
        let cases = fixture.missing_cases(Vec::new(), SearchFixture::twin_type());
        assert_eq!(cases.count(), 1);
        assert!(matches!(cases.shown()[0].as_slice(), [Witness::Wild]));
    }

    #[test]
    fn a_row_of_wildcards_leaves_no_case() {
        let fixture = SearchFixture::new();
        let cases = fixture.missing_cases(vec![CoverPattern::wild()], SearchFixture::twin_type());
        assert_eq!(cases.count(), 0);
    }

    #[test]
    fn rows_without_columns_leave_no_case() {
        let fixture = SearchFixture::new();
        let cases = fixture.missing_cases_in(vec![SearchFixture::end()], &[]);
        assert_eq!(cases.count(), 0);
    }

    #[test]
    fn fields_of_one_type_are_searched_without_expanding_covered_rows() {
        let fixture = SearchFixture::new();
        let visited =
            fixture.visited_matrices(SearchFixture::wide_arms(), SearchFixture::wide_type());
        assert!(
            visited <= MOST_MATRICES_FOR_WIDE_ARMS,
            "visited {visited} matrices"
        );
    }

    #[test]
    fn a_long_list_shows_a_few_cases_and_counts_every_case() {
        let fixture = SearchFixture::new();
        let cases = fixture.missing_cases(
            SearchFixture::flags_each_with_the_last_flag(),
            SearchFixture::flags_type(),
        );
        assert_eq!(cases.shown().len(), MissingCases::SHOWN_LIMIT);
        assert_eq!(cases.count(), 1 << (SearchFixture::FLAG_FIELDS - 1));
    }

    #[test]
    fn repeated_matrices_keep_the_search_small() {
        let fixture = SearchFixture::new();
        let visited = fixture.visited_matrices(
            SearchFixture::flags_each_with_the_last_flag(),
            SearchFixture::flags_type(),
        );
        assert!(
            visited <= MOST_MATRICES_FOR_FLAG_ARMS,
            "visited {visited} matrices"
        );
    }
}
