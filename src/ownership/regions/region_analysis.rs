use rustc_hash::FxHashSet;

use super::borrowing_closure_search::BorrowingClosureSearch;
use super::covered_definition::CoveredDefinition;
use super::covered_functions::CoveredFunctions;
use super::lending_closure_choice::LendingClosureChoice;
use super::lending_closures::LendingClosures;
use super::region_record::RegionRecord;
use super::result_borrows::ResultBorrows;
use crate::core::BindingId;
use crate::types::{DefinitionTable, Regions, TypedProgram};

pub struct RegionAnalysis<'a> {
    program: &'a TypedProgram,
    definitions: &'a DefinitionTable<'a>,
    flows: ResultBorrows<'a>,
    functions: CoveredFunctions<'a>,
    covered: Vec<CoveredDefinition<'a>>,
}

impl<'a> RegionAnalysis<'a> {
    pub fn new(
        program: &'a TypedProgram,
        definitions: &'a DefinitionTable<'a>,
        covered: &'a FxHashSet<BindingId>,
    ) -> Self {
        let search = BorrowingClosureSearch::new(program);
        let functions = CoveredFunctions::new(definitions, covered);
        Self {
            program,
            definitions,
            flows: ResultBorrows::new(program, definitions),
            covered: (functions.definitions())
                .map(|definition| search.covering(definition))
                .collect(),
            functions,
        }
    }

    pub fn regions(&self) -> Regions {
        RegionRecord::new(self.program, self.definitions, &self.flows)
            .of(&self.covered, &self.functions)
    }

    pub fn lending_closures(&self) -> LendingClosures {
        LendingClosureChoice::new(self.program, self.definitions, &self.flows).among(&self.covered)
    }
}
