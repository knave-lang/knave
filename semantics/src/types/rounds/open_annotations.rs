use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::missing_annotations::MissingAnnotations;
use super::open_reports::OpenReports;
use super::open_round_end::OpenRoundEnd;
use super::round_errors::RoundErrors;
use super::unsettled_reads::UnsettledReads;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::bounds::{BoundLinks, BoundOrigins, HeldBound};
use crate::types::fields::{
    FieldBoundProblems, JudgedReads, OpenReadFacts, PossiblyPrivateRead, SettledRead,
};
use crate::types::ty::TypeVar;
use crate::types::unification::{TypeVariables, Unifier};

#[derive(Default)]
pub(in crate::types) struct OpenAnnotations {
    missing: MissingAnnotations,
    reads: OpenReadFacts,
    held: Vec<HeldBound>,
}

impl OpenAnnotations {
    pub(in crate::types) fn new(
        settled: Rc<FxHashMap<Span, SettledRead>>,
        judged: JudgedReads,
    ) -> Self {
        Self {
            missing: MissingAnnotations::default(),
            reads: OpenReadFacts::new(settled, judged),
            held: Vec::new(),
        }
    }

    pub(in crate::types) fn defer(
        &mut self,
        definition: BindingId,
        open_vars: Vec<TypeVar>,
        diagnostic: Diagnostic,
    ) {
        self.missing.defer(definition, open_vars, diagnostic);
    }

    pub(in crate::types) fn note_open_after_finalizer(&mut self, unifier: &Unifier) {
        self.missing
            .note_open_after_finalizer(TypeVariables::new(unifier));
    }

    pub(in crate::types) fn hold(
        &mut self,
        problems: FieldBoundProblems,
        read: String,
        origins: BoundOrigins,
    ) {
        self.held.push(HeldBound::new(problems, read, origins));
    }

    pub(in crate::types) fn reads_mut(&mut self) -> &mut OpenReadFacts {
        &mut self.reads
    }

    pub(in crate::types) fn open_read_count(&self) -> usize {
        self.reads.opened_count() + self.held.len()
    }

    pub(in crate::types) fn end_round(
        &mut self,
        unifier: &Unifier,
        errors: Option<&RoundErrors>,
    ) -> OpenRoundEnd {
        let mut missing = std::mem::take(&mut self.missing);
        let fixed_later = missing.retire_fixed_later(TypeVariables::new(unifier));
        OpenRoundEnd {
            missing: self.take_reports(missing, unifier, errors),
            held: std::mem::take(&mut self.held),
            possibly_private_reads: self.take_possibly_private_reads(unifier),
            fixed_later,
        }
    }

    fn take_possibly_private_reads(&mut self, unifier: &Unifier) -> Vec<PossiblyPrivateRead> {
        (self.reads.possibly_private_mut().take().into_iter())
            .map(|read| read.resolved(unifier))
            .collect()
    }

    fn take_reports(
        &mut self,
        mut missing: MissingAnnotations,
        unifier: &Unifier,
        errors: Option<&RoundErrors>,
    ) -> OpenReports {
        let opened = self.reads.take_opened();
        if missing.is_empty() {
            return OpenReports::default();
        }
        let variables = TypeVariables::new(unifier);
        let links = BoundLinks::of(unifier);
        if let Some(errors) = errors {
            missing.retire_explained(&errors.explanation(&links, variables));
        }
        UnsettledReads::new(variables, &links, opened).report(missing)
    }
}

#[cfg(test)]
mod tests {
    use super::OpenAnnotations;
    use crate::types::bounds::BoundOrigins;
    use crate::types::facts::MacroCallSites;
    use crate::types::fields::FieldBoundProblems;

    #[test]
    fn a_held_read_counts_as_open() {
        let mut annotations = OpenAnnotations::default();
        let problems = FieldBoundProblems::new("has", "a", MacroCallSites::span(0));
        annotations.hold(problems, "_".to_string(), BoundOrigins::none());
        assert_eq!(annotations.open_read_count(), 1);
    }
}
