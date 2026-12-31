use crate::types::open_annotations::OpenAnnotations;
use crate::types::program_end_sources::ProgramEndSources;
use crate::types::schemes::Schemes;
use crate::types::unification::Unifier;

pub(in crate::types) struct RoundClosingSources<'a> {
    pub(in crate::types) schemes: &'a Schemes,
    pub(in crate::types) unifier: &'a Unifier,
    pub(in crate::types) open_annotations: &'a mut OpenAnnotations,
    pub(in crate::types) program_end: ProgramEndSources<'a>,
}
