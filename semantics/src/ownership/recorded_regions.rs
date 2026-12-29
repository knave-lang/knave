use super::closure_forms::ClosureFormChoice;
use super::reach_search::ReachSearch;
use super::regions::RegionAnalysis;
use super::signatures::MethodElisions;
use crate::types::{DefinitionTable, TypedProgram};

pub(super) struct RecordedRegions;

impl RecordedRegions {
    pub(super) fn write(program: &mut TypedProgram) {
        let definitions = DefinitionTable::of(program);
        let reaches = ReachSearch::of_main_and_user_definitions(program, &definitions);
        let analysis = RegionAnalysis::new(program, &definitions, &reaches.from_user_definitions);
        let regions = analysis.regions();
        let method_lifetimes =
            MethodElisions::new(program, &definitions, &regions).of_every_method();
        let lending = analysis.lending_closures();
        program.ownership.reach = reaches.main;
        program.ownership.regions = regions;
        program.ownership.method_lifetimes = method_lifetimes;
        let forms = ClosureFormChoice::of(program, &lending);
        program.ownership.regions.record_closure_forms(forms);
    }
}
