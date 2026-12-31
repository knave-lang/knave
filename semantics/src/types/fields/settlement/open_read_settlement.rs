mod reader_survey;

use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use self::reader_survey::{ReaderRead, ReaderSurvey, SurveyedCopies};
use super::round_failure::RoundFailure;
use super::settlement_failure::SettlementFailure;
use super::settlement_verdicts::SettlementVerdicts;
use crate::core::BindingId;
use crate::expand::Program;
use crate::source::Span;
use crate::types::check_round::{CheckRound, ReadGrowth, RoundGrowth};
use crate::types::field_copies::{CopyFit, CopyPlan, CopyPlanner, CopyingReaders, ReadGenerics};
use crate::types::fields::settlement::{PossiblyPrivateReadCheck, PrivateReadVerdict};
use crate::types::fields::{
    FieldReader, FieldReaders, JudgedReads, PinnedOwners, PinnedStruct, SettledRead,
};
use crate::types::instantiation::InstantiationReport;
use crate::types::program::DefinitionGraph;
use crate::types::runs::RoundFacts;
use crate::types::ty::{SuggestedType, Type, TypeDisplay};
use crate::types::typed::TypedProgram;

pub(in crate::types) struct OpenReadSettlement<'p> {
    program: &'p Program,
    graph: &'p DefinitionGraph<'p>,
    facts: &'p RoundFacts,
}

enum OpenReadOutcome {
    Grown(ReadGrowth),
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
    pub(in crate::types) fn new(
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

    pub(in crate::types) fn after(&self, round: CheckRound) -> CheckRound {
        match round {
            CheckRound::Checked(typed) => self.checked(typed),
            CheckRound::FailedWithProgram(failure, typed) => self.after_failure(typed, failure),
            ended => ended,
        }
    }

    fn checked(&self, typed: Box<TypedProgram>) -> CheckRound {
        let verdict = self.private_reads(&typed);
        let refusals = verdict.refusals(&typed);
        if refusals.is_empty() {
            self.round(typed, verdict)
        } else {
            CheckRound::Failed(refusals)
        }
    }

    fn private_reads(&self, typed: &TypedProgram) -> PrivateReadVerdict {
        let known = self.facts.learned().sites().private_reads().clone();
        match known.judged() {
            JudgedReads::Every => known,
            JudgedReads::Each(_) => {
                PossiblyPrivateReadCheck::new(self.program, self.graph, typed).verdict_after(known)
            }
        }
    }

    fn round(&self, typed: Box<TypedProgram>, verdict: PrivateReadVerdict) -> CheckRound {
        match self.settle(&typed) {
            OpenReadOutcome::Grown(growth) => {
                CheckRound::Grown(RoundGrowth::Reads(growth, verdict), typed.checking)
            }
            OpenReadOutcome::Unsettled(verdicts) => match verdicts.into_failure() {
                Some(SettlementFailure::Refused(failure) | SettlementFailure::Waiting(failure)) => {
                    CheckRound::Failed(failure)
                }
                None => CheckRound::Checked(typed),
            },
        }
    }

    fn after_failure(&self, typed: Box<TypedProgram>, failure: RoundFailure) -> CheckRound {
        let verdict = self.private_reads(&typed);
        match self.settle(&typed) {
            OpenReadOutcome::Grown(growth) => {
                CheckRound::Grown(RoundGrowth::Reads(growth, verdict), typed.checking)
            }
            OpenReadOutcome::Unsettled(verdicts) => {
                let mut failures = failure.ended(verdicts);
                failures.extend(verdict.refusals(&typed));
                CheckRound::Failed(failures)
            }
        }
    }

    fn settle(&self, typed: &TypedProgram) -> OpenReadOutcome {
        let readers = FieldReaders::of_reached(typed);
        let open: Vec<FieldReader> = (readers.iter())
            .filter_map(|reader| self.unsettled(reader.clone()))
            .collect();
        if open.is_empty() && self.facts.copies().copies().is_empty() {
            return OpenReadOutcome::Unsettled(SettlementVerdicts::default());
        }
        let report = InstantiationReport::of(self.program, self.graph, typed);
        let pinned = PinnedOwners::new(&report, typed, self.graph).of(&open);
        let definitions = CopyingReaders::new(&report, typed, self.graph).of(&readers, |reader| {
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
        for reader in open {
            let owner = pinned.get(&PinnedOwners::key(&reader)).copied();
            tally.add(&reader, survey.read(&reader, owner));
        }
        let display = TypeDisplay::new(&typed.bindings, &typed.generics);
        match tally.outcome(self.facts.learned().sites().settled_reads().len(), &display) {
            OpenReadOutcome::Unsettled(verdicts) => self.copied(plan, verdicts),
            grown => grown,
        }
    }

    fn copied(&self, plan: CopyPlan, verdicts: SettlementVerdicts) -> OpenReadOutcome {
        if plan.extends(self.facts.copies()) {
            OpenReadOutcome::Grown(ReadGrowth::Copies(Rc::new(plan)))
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
            self.verdicts.agree(*span, SuggestedType::of(display, read));
        }
        (self.settled).extend(
            agreed
                .into_iter()
                .map(|(span, read)| (span, SettledRead::Read(read))),
        );
        if self.may_settle && self.settled.len() > known {
            OpenReadOutcome::Grown(ReadGrowth::Settled(self.settled))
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
