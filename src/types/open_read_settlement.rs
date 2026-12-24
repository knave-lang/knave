use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::check_round::{CheckRound, RoundGrowth};
use super::display::TypeDisplay;
use super::field_copies::{CopyFit, CopyPlan, CopyPlanner, CopyingDefinitions, CopyingReaders};
use super::fields::{FieldReader, FieldReaders};
use super::graph::DefinitionGraph;
use super::pinned_owners::PinnedOwners;
use super::pinning::InstantiationReport;
use super::problems::InferredBoundProblems;
use super::reaching_reads::ReachingReads;
use super::reader_shape::ReaderShape;
use super::round_facts::RoundFacts;
use super::settled_read::SettledRead;
use super::settlement::FailureKind;
use super::settlement::RoundFailure;
use super::settlement::SettlementFailure;
use super::settlement::SettlementVerdicts;
use super::ty::Type;
use super::type_paster::TypePaster;
use super::typed::TypedProgram;
use super::written_refusal::{ReadRefusal, UseRefusal, WrittenRefusal};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::expand::Program;
use crate::source::Span;

pub(super) struct OpenReadSettlement<'p> {
    program: &'p Program,
    graph: &'p DefinitionGraph<'p>,
    facts: &'p RoundFacts,
}

enum OpenReadOutcome {
    Settled(FxHashMap<Span, SettledRead>),
    Copied(CopyPlan),
    Unsettled(SettlementVerdicts),
}

struct ReadTally {
    settled: FxHashMap<Span, SettledRead>,
    pinned: FxHashMap<Span, BindingId>,
    waiting_reads: FxHashSet<Span>,
    agreed: FxHashMap<Span, Type>,
    verdicts: SettlementVerdicts,
}

struct ReaderSurvey<'s> {
    report: &'s InstantiationReport,
    typed: &'s TypedProgram,
    misfits: FxHashSet<BindingId>,
    definitions: &'s CopyingDefinitions,
    plan: &'s CopyPlan,
}

enum ReaderRead {
    Agreed(Type),
    Pinned(BindingId),
    Unreached,
    Copied,
    Waiting(Diagnostic),
    Refused(Diagnostic),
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

    fn round(&self, typed: Box<TypedProgram>) -> CheckRound {
        match self.settle(&typed, CopyFit::new(&typed).misfits()) {
            OpenReadOutcome::Settled(reads) => {
                Self::grown(&typed, RoundGrowth::SettledReads(reads))
            }
            OpenReadOutcome::Copied(plan) => {
                Self::grown(&typed, RoundGrowth::Copies(Rc::new(plan)))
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
        match self.settle(&typed, CopyFit::new(&typed).misfits()) {
            OpenReadOutcome::Settled(reads) => {
                Self::grown(&typed, RoundGrowth::SettledReads(reads))
            }
            OpenReadOutcome::Copied(plan) => {
                Self::grown(&typed, RoundGrowth::Copies(Rc::new(plan)))
            }
            OpenReadOutcome::Unsettled(verdicts) => CheckRound::Failed(failure.ended(verdicts)),
        }
    }

    fn grown(typed: &TypedProgram, growth: RoundGrowth) -> CheckRound {
        CheckRound::Grown(growth, typed.checking)
    }

    fn settle(&self, typed: &TypedProgram, misfits: FxHashSet<BindingId>) -> OpenReadOutcome {
        let readers = FieldReaders::of(typed);
        let open = self.open_readers(typed);
        if open.is_empty() && self.facts.copies().copies().is_empty() {
            return OpenReadOutcome::Unsettled(SettlementVerdicts::default());
        }
        let report = InstantiationReport::of(self.program, self.graph, typed);
        let pinned = PinnedOwners::new(&report, typed, self.graph).of(&open);
        let definitions = CopyingReaders::new(&report, typed, self.graph).of(&readers, |reader| {
            pinned.contains_key(&PinnedOwners::key(reader))
        });
        let plan = CopyPlanner::new(&report, typed, &definitions.copying)
            .plan()
            .joined(self.facts.copies());
        let survey = ReaderSurvey {
            report: &report,
            typed,
            misfits,
            definitions: &definitions,
            plan: &plan,
        };
        let mut tally = ReadTally::new(self.facts.settled_reads().as_ref().clone());
        for reader in open {
            let owner = pinned.get(&PinnedOwners::key(&reader)).copied();
            tally.add(&reader, survey.read(&reader, owner));
        }
        let display = TypeDisplay::new(&typed.bindings, &typed.generics);
        match tally.outcome(self.facts.settled_reads().len(), &display) {
            OpenReadOutcome::Unsettled(verdicts) => self.copied(plan, verdicts),
            settled => settled,
        }
    }

    fn copied(&self, plan: CopyPlan, verdicts: SettlementVerdicts) -> OpenReadOutcome {
        if plan.extends(self.facts.copies()) {
            OpenReadOutcome::Copied(plan)
        } else {
            OpenReadOutcome::Unsettled(verdicts)
        }
    }

    fn open_readers(&self, typed: &TypedProgram) -> Vec<FieldReader> {
        let readers = FieldReaders::of(typed).into_iter();
        readers
            .filter_map(|reader| self.unsettled(reader))
            .collect()
    }

    fn unsettled(&self, mut reader: FieldReader) -> Option<FieldReader> {
        (reader.inferred_at).retain_unsettled(self.facts.settled_reads());
        reader.inferred_at.is_inferred().then_some(reader)
    }
}

impl ReaderSurvey<'_> {
    fn read(&self, reader: &FieldReader, pinned: Option<BindingId>) -> ReaderRead {
        if self.is_copied(reader) {
            return ReaderRead::Copied;
        }
        if self.awaits_a_call(reader) {
            return ReaderRead::Unreached;
        }
        if self.definitions.withheld.contains(&reader.binding) {
            return self.withheld_read(reader);
        }
        match pinned {
            Some(owner) => ReaderRead::Pinned(owner),
            None => self.reaching_read(reader),
        }
    }

    fn is_copied(&self, reader: &FieldReader) -> bool {
        self.plan.serves(reader.binding) && !self.misfits.contains(&reader.binding)
    }

    fn awaits_a_call(&self, reader: &FieldReader) -> bool {
        self.definitions.copying.contains(&reader.binding)
            && !self.misfits.contains(&reader.binding)
    }

    fn withheld_read(&self, reader: &FieldReader) -> ReaderRead {
        match self.definitions.open_read(reader) {
            Some(read) => ReaderRead::Refused(Self::open_struct(reader, read)),
            None => ReaderRead::Unreached,
        }
    }

    fn reaching_read(&self, reader: &FieldReader) -> ReaderRead {
        let Some(read) = reader.inferred_at.first() else {
            return ReaderRead::Unreached;
        };
        let problems = InferredBoundProblems::new(&reader.field, read);
        let Ok(reads) = ReachingReads::new(self.report, self.typed).of(reader) else {
            return ReaderRead::Waiting(Self::open_struct(reader, read));
        };
        match reads.distinct().as_slice() {
            [] => ReaderRead::Unreached,
            [_] if ReaderShape::new(self.typed).changes_a_field(reader) => {
                let changes = WrittenRefusal::Use(UseRefusal::ChangesField);
                ReaderRead::Refused(problems.unkept(changes, None))
            }
            [reached] => ReaderRead::Agreed(reached.read.read.clone()),
            _ if let Some(open) = self.definitions.open_read(reader) => {
                ReaderRead::Refused(Self::open_struct(reader, open))
            }
            _ if reads.reads_function() => {
                let function = WrittenRefusal::Read(ReadRefusal::Function);
                ReaderRead::Refused(problems.unkept(function, None))
            }
            _ => ReaderRead::Refused(problems.differing_reads(&reads.shown(self.typed))),
        }
    }

    fn open_struct(reader: &FieldReader, read: Span) -> Diagnostic {
        let problems = InferredBoundProblems::new(&reader.field, read);
        problems.unkept(WrittenRefusal::Read(ReadRefusal::OpenStruct), None)
    }
}

impl ReadTally {
    fn new(settled: FxHashMap<Span, SettledRead>) -> Self {
        Self {
            settled,
            pinned: FxHashMap::default(),
            waiting_reads: FxHashSet::default(),
            agreed: FxHashMap::default(),
            verdicts: SettlementVerdicts::default(),
        }
    }

    fn add(&mut self, reader: &FieldReader, read: ReaderRead) {
        let spans = reader.inferred_at.spans();
        match read {
            ReaderRead::Agreed(read) => {
                (self.agreed).extend(spans.map(|span| (span, read.clone())));
            }
            ReaderRead::Pinned(owner) => self.pinned.extend(spans.map(|span| (span, owner))),
            ReaderRead::Unreached | ReaderRead::Copied => {}
            ReaderRead::Waiting(refusal) => {
                self.waiting_reads.extend(spans);
                self.verdicts.wait(refusal)
            }
            ReaderRead::Refused(refusal) => self.verdicts.refuse(spans, refusal),
        }
    }

    fn outcome(mut self, known: usize, display: &TypeDisplay) -> OpenReadOutcome {
        self.settle_pinned();
        let agreed = std::mem::take(&mut self.agreed);
        for (span, read) in &agreed {
            self.verdicts.agree(*span, TypePaster::paste(display, read));
        }
        (self.settled).extend(
            agreed
                .into_iter()
                .map(|(span, read)| (span, SettledRead::Read(read))),
        );
        let refused = self.verdicts.failure_kind() == Some(FailureKind::Refused);
        if !refused && self.settled.len() > known {
            OpenReadOutcome::Settled(self.settled)
        } else {
            OpenReadOutcome::Unsettled(self.verdicts)
        }
    }

    fn settle_pinned(&mut self) {
        for (read, owner) in std::mem::take(&mut self.pinned) {
            if !self.waiting_reads.contains(&read) {
                (self.settled)
                    .entry(read)
                    .or_insert(SettledRead::Owner(owner));
            }
        }
    }
}
