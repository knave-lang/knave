use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_links::BoundLinks;
use super::bounds::{BoundOrigins, HeldBound};
use super::fields::FieldBoundProblems;
use super::missing_annotations::MissingAnnotations;
use super::open_read_facts::OpenReadFacts;
use super::open_reports::OpenReports;
use super::open_round_end::OpenRoundEnd;
use super::round_errors::RoundErrors;
use super::settled_read::SettledRead;
use super::ty::TypeVar;
use super::type_variables::TypeVariables;
use super::unifier::Unifier;
use super::unsettled_reads::UnsettledReads;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

#[derive(Default)]
pub(super) struct OpenAnnotations {
    missing: MissingAnnotations,
    reads: OpenReadFacts,
    held: Vec<HeldBound>,
}

impl OpenAnnotations {
    pub(super) fn new(settled: Rc<FxHashMap<Span, SettledRead>>) -> Self {
        Self {
            missing: MissingAnnotations::default(),
            reads: OpenReadFacts::new(settled),
            held: Vec::new(),
        }
    }

    pub(super) fn defer(
        &mut self,
        definition: BindingId,
        open_vars: Vec<TypeVar>,
        diagnostic: Diagnostic,
    ) {
        self.missing.defer(definition, open_vars, diagnostic);
    }

    pub(super) fn note_open_after_finalizer(&mut self, unifier: &Unifier) {
        self.missing
            .note_open_after_finalizer(TypeVariables::new(unifier));
    }

    pub(super) fn hold(
        &mut self,
        problems: FieldBoundProblems,
        read: String,
        origins: BoundOrigins,
    ) {
        self.held.push(HeldBound::new(problems, read, origins));
    }

    pub(super) fn reads_mut(&mut self) -> &mut OpenReadFacts {
        &mut self.reads
    }

    pub(super) fn take_requested(&mut self) -> FxHashSet<Rc<str>> {
        self.reads.take_requested()
    }

    pub(super) fn end_round(
        &mut self,
        unifier: &Unifier,
        errors: Option<&RoundErrors>,
    ) -> OpenRoundEnd {
        let mut missing = std::mem::take(&mut self.missing);
        let fixed_later = missing.retire_fixed_later(TypeVariables::new(unifier));
        OpenRoundEnd {
            missing: self.take_reports(missing, unifier, errors),
            held: std::mem::take(&mut self.held),
            fixed_later,
        }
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
