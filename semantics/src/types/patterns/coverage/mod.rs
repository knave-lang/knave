mod coverage_verdict;
mod exhaustiveness;
mod match_coverage;
mod matrix;
mod missing_case_search;
mod missing_cases;
mod query;
#[cfg(test)]
mod search_fixture;
mod unreachable_arm;
mod usefulness;
mod witness;
mod witness_text;

#[cfg(test)]
use exhaustiveness::Exhaustiveness;
pub(in crate::types) use match_coverage::MatchCoverage;
pub(in crate::types) use matrix::ConstructorCatalog;
use matrix::{ColumnHead, Constructor, ConstructorTag, CoverPattern, PatternGuard, PatternMatrix};
#[cfg(test)]
use missing_cases::MissingCases;
#[cfg(test)]
use search_fixture::SearchFixture;
#[cfg(test)]
use unreachable_arm::UnreachableArm;
#[cfg(test)]
use witness::Witness;
pub(in crate::types) use witness_text::WitnessText;
