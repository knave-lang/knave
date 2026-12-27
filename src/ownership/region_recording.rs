use super::closure_forms::ClosureFormChoice;
use super::reach_search::ReachSearch;
use super::regions::RegionAnalysis;
use crate::types::{DefinitionTable, TypedProgram};

pub struct RegionRecording;

impl RegionRecording {
    pub fn record(program: &mut TypedProgram) {
        let definitions = DefinitionTable::of(program);
        let reaches = ReachSearch::of_main_and_user_definitions(program, &definitions);
        let analysis = RegionAnalysis::new(program, &definitions, &reaches.from_user_definitions);
        let regions = analysis.regions();
        let lending = analysis.lending_closures();
        program.ownership.reach = reaches.main;
        program.ownership.regions = regions;
        let forms = ClosureFormChoice::of(program, &lending);
        program.ownership.regions.record_closure_forms(forms);
    }
}
