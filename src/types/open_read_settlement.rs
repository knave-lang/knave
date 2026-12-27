mod reader_survey;

use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use self::reader_survey::{ReaderRead, ReaderSurvey, SurveyedCopies};
use super::check_round::{CheckRound, RoundGrowth};
use super::display::TypeDisplay;
use super::field_copies::{CopyFit, CopyPlan, CopyPlanner, CopyingReaders, ReadGenerics};
use super::fields::{
    BorrowedFieldChanges, ChangingReaders, FieldReader, FieldReaders, LendingReaders,
};
use super::graph::DefinitionGraph;
use super::pinned_owners::PinnedOwners;
use super::pinning::InstantiationReport;
use super::reader_shape::ReaderShape;
use super::runs::RoundFacts;
use super::settled_read::{PinnedStruct, SettledRead};
use super::settlement::RoundFailure;
use super::settlement::SettlementFailure;
use super::settlement::SettlementVerdicts;
use super::ty::Type;
use super::type_paster::TypePaster;
use super::typed::TypedProgram;
use crate::core::BindingId;
use crate::expand::Program;
use crate::source::Span;

pub(super) struct OpenReadSettlement<'p> {
    program: &'p Program,
    graph: &'p DefinitionGraph<'p>,
    facts: &'p RoundFacts,
}

enum OpenReadOutcome {
    Grown(RoundGrowth),
    Unsettled(SettlementVerdicts),
}

struct PinnedRead {
    function: BindingId,
    read: Span,
    owner: PinnedStruct,
}

struct ReadTally {
    read_owners: ReadGenerics,
    settled: FxHashMap<Span, SettledRead>,
    pinned: Vec<PinnedRead>,
    waiting_reads: FxHashSet<Span>,
    waiting_functions: FxHashSet<BindingId>,
    agreed: FxHashMap<Span, Type>,
    may_settle: bool,
    verdicts: SettlementVerdicts,
}

impl<'p> OpenReadSettlement<'p> {
    pub(super) fn new(
        program: &'p Program,
        graph: &'p DefinitionGraph<'p>,
        facts: &'p RoundFacts,
    ) -> Self {
        Self {
            program,
            graph,
            facts,
        }
    }

    pub(super) fn after(&self, round: CheckRound) -> CheckRound {
        match round {
            CheckRound::Checked(typed) => self.round(typed),
            CheckRound::FailedWithProgram(failure, typed) => self.after_failure(typed, failure),
            ended => ended,
        }
    }

    fn round(&self, mut typed: Box<TypedProgram>) -> CheckRound {
        let readers = FieldReaders::of(&typed);
        Self::record_parameter_modes(&mut typed, &readers);
        match self.settle(&typed, &readers) {
            OpenReadOutcome::Grown(growth) => CheckRound::Grown(growth, typed.checking),
            OpenReadOutcome::Unsettled(verdicts) => match verdicts.into_failure() {
                Some(SettlementFailure::Refused(failure) | SettlementFailure::Waiting(failure)) => {
                    CheckRound::Failed(failure)
                }
                None => CheckRound::Checked(typed),
            },
        }
    }

    fn after_failure(&self, mut typed: Box<TypedProgram>, failure: RoundFailure) -> CheckRound {
        let readers = FieldReaders::of(&typed);
        Self::record_parameter_modes(&mut typed, &readers);
        match self.settle(&typed, &readers) {
            OpenReadOutcome::Grown(growth) => CheckRound::Grown(growth, typed.checking),
            OpenReadOutcome::Unsettled(verdicts) => CheckRound::Failed(failure.ended(verdicts)),
        }
    }

    fn record_parameter_modes(typed: &mut TypedProgram, readers: &[FieldReader]) {
        typed.ownership.parameter_modes = LendingReaders::new(typed).parameter_modes(readers);
    }

    fn settle(&self, typed: &TypedProgram, readers: &[FieldReader]) -> OpenReadOutcome {
        let changes_a_field = ChangingReaders::any_among(typed, readers);
        if changes_a_field && let Some(refused) = self.refused_changes(typed, readers) {
            return OpenReadOutcome::Unsettled(refused);
        }
        self.settle_readers(typed, &FieldReaders::of_reached(typed))
    }

    fn settle_readers(&self, typed: &TypedProgram, readers: &[FieldReader]) -> OpenReadOutcome {
        let open: Vec<FieldReader> = (readers.iter())
            .filter_map(|reader| self.unsettled(reader.clone()))
            .collect();
        if open.is_empty() && !self.may_copy(typed, readers) {
            return OpenReadOutcome::Unsettled(SettlementVerdicts::default());
        }
        let report = InstantiationReport::of(self.program, self.graph, typed);
        let pinned = PinnedOwners::new(&report, typed, self.graph).of(&open);
        let definitions = CopyingReaders::new(&report, typed, self.graph).of(readers, |reader| {
            pinned.contains_key(&PinnedOwners::key(reader))
        });
        let plan = CopyPlanner::new(&report, typed, definitions.copying())
            .plan()
            .joined(self.facts.copies());
        let copies = SurveyedCopies {
            misfits: CopyFit::new(typed).misfits(),
            definitions: &definitions,
            plan: &plan,
        };
        let survey = ReaderSurvey::new(&report, typed, copies);
        let mut tally = ReadTally::new(
            ReadGenerics::read_from_another_owner(&open),
            self.facts
                .learned()
                .sites()
                .settled_reads()
                .as_ref()
                .clone(),
        );
        for reader in &open {
            let owner = pinned.get(&PinnedOwners::key(reader)).copied();
            tally.add(reader, survey.read(reader, owner));
        }
        let display = TypeDisplay::new(&typed.bindings, &typed.generics);
        match tally.outcome(self.facts.learned().sites().settled_reads().len(), &display) {
            OpenReadOutcome::Unsettled(verdicts) => self.copied(plan, verdicts),
            grown => grown,
        }
    }

    fn refused_changes(
        &self,
        typed: &TypedProgram,
        readers: &[FieldReader],
    ) -> Option<SettlementVerdicts> {
        let report = InstantiationReport::of(self.program, self.graph, typed);
        let changing = ChangingReaders::of(&report, typed, readers);
        let changes = BorrowedFieldChanges::new(typed, &changing);
        let mut verdicts = SettlementVerdicts::default();
        for reader in readers {
            for refusal in changes.refused(reader) {
                verdicts.refuse(reader.inferred_at.spans(), refusal);
            }
        }
        verdicts.failure_kind().is_some().then_some(verdicts)
    }

    fn may_copy(&self, typed: &TypedProgram, readers: &[FieldReader]) -> bool {
        !self.facts.copies().copies().is_empty()
            || (readers.iter()).any(|reader| Self::must_copy(typed, reader))
    }

    fn must_copy(typed: &TypedProgram, reader: &FieldReader) -> bool {
        ReaderShape::new(typed).change_refusal(reader).is_some()
    }

    fn copied(&self, plan: CopyPlan, verdicts: SettlementVerdicts) -> OpenReadOutcome {
        if plan.extends(self.facts.copies()) {
            OpenReadOutcome::Grown(RoundGrowth::Copies(Rc::new(plan)))
        } else {
            OpenReadOutcome::Unsettled(verdicts)
        }
    }

    fn unsettled(&self, mut reader: FieldReader) -> Option<FieldReader> {
        (reader.inferred_at).retain_unsettled(self.facts.learned().sites().settled_reads());
        reader.inferred_at.is_inferred().then_some(reader)
    }
}

impl ReadTally {
    fn new(read_owners: ReadGenerics, settled: FxHashMap<Span, SettledRead>) -> Self {
        Self {
            read_owners,
            settled,
            pinned: Vec::new(),
            waiting_reads: FxHashSet::default(),
            waiting_functions: FxHashSet::default(),
            agreed: FxHashMap::default(),
            may_settle: true,
            verdicts: SettlementVerdicts::default(),
        }
    }

    fn add(&mut self, reader: &FieldReader, read: ReaderRead) {
        let spans = reader.inferred_at.spans();
        match read {
            ReaderRead::Agreed(read) => {
                (self.agreed).extend(spans.map(|span| (span, read.clone())));
            }
            ReaderRead::Pinned(owner) => {
                (self.pinned).extend(reader.inferred_at.reads().map(|read| PinnedRead {
                    function: reader.binding,
                    read: read.read(),
                    owner: PinnedStruct::new(owner, read.references()),
                }))
            }
            ReaderRead::Unreached | ReaderRead::Copied => {}
            ReaderRead::Waiting(refusal) => {
                self.waiting_reads.extend(spans);
                if !self.read_owners.contain(reader.owner) {
                    self.waiting_functions.insert(reader.binding);
                }
                self.verdicts.wait(refusal)
            }
            ReaderRead::RefusedWhileOpen(refusal) => self.verdicts.refuse(spans, refusal),
            ReaderRead::Refused(refusal) => {
                self.may_settle = false;
                self.verdicts.refuse(spans, refusal)
            }
        }
    }

    fn outcome(mut self, known: usize, display: &TypeDisplay) -> OpenReadOutcome {
        self.settle_owners();
        let agreed = std::mem::take(&mut self.agreed);
        for (span, read) in &agreed {
            self.verdicts.agree(*span, TypePaster::paste(display, read));
        }
        (self.settled).extend(
            agreed
                .into_iter()
                .map(|(span, read)| (span, SettledRead::Read(read))),
        );
        if self.may_settle && self.settled.len() > known {
            OpenReadOutcome::Grown(RoundGrowth::SettledReads(self.settled))
        } else {
            OpenReadOutcome::Unsettled(self.verdicts)
        }
    }

    fn settle_owners(&mut self) {
        for pin in std::mem::take(&mut self.pinned) {
            if !self.waits(&pin) {
                (self.settled)
                    .entry(pin.read)
                    .or_insert(SettledRead::Owner(pin.owner));
            }
        }
    }

    fn waits(&self, pin: &PinnedRead) -> bool {
        self.waiting_functions.contains(&pin.function) || self.waiting_reads.contains(&pin.read)
    }
}
