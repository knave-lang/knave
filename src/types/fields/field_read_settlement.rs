use rustc_hash::FxHashMap;

use super::changing_readers::ChangingReaders;
use super::field_change_plan::FieldChangePlan;
use super::field_owner_problems::FieldOwnerProblems;
use super::field_read_site::FieldReadSite;
use super::field_reader::FieldReader;
use super::field_readers::FieldReaders;
use super::field_traits::FieldTraitPlan;
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::types::declarations::Declarations;
use crate::types::field_copies::CopyPlacement;
use crate::types::inherited_refusals::InheritedRefusals;
use crate::types::pinning::InstantiationReport;
use crate::types::problems::InferredBoundProblems;
use crate::types::reaching_read_set::ReachingReadSet;
use crate::types::reaching_reads::ReachingReads;
use crate::types::read_settlements::ReadSettlements;
use crate::types::reader_shape::ReaderShape;
use crate::types::refusal_wording::RefusalWording;
use crate::types::refused_read::RefusedRead;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};
use crate::types::unborrowed::Unborrowed;
use crate::types::written_refusal::{ReadRefusal, WrittenRefusal};
use crate::types::written_signatures::WrittenSignatures;

pub struct FieldReadSettlement<'r> {
    report: &'r InstantiationReport,
    written: WrittenSignatures,
}

#[derive(Default)]
struct Tally {
    settlements: ReadSettlements,
    errors: Diagnostics,
    plans: FxHashMap<BindingId, FieldTraitPlan>,
    inherited: InheritedRefusals,
    changing: ChangingReaders,
}

impl<'r> FieldReadSettlement<'r> {
    pub fn new(report: &'r InstantiationReport, program: &Program) -> Self {
        Self {
            report,
            written: WrittenSignatures::of(program),
        }
    }

    pub fn settle(&self, program: &mut TypedProgram) -> Result<(), Diagnostics> {
        CopyPlacement::new(program).place();
        let readers = Self::readers(program);
        if readers.is_empty() {
            return Ok(());
        }
        let mut tally = Tally {
            changing: ChangingReaders::of(self.report, program, &readers),
            ..Tally::default()
        };
        let shapes = ReaderShape::new(program);
        for reader in readers {
            self.count(&shapes, reader, &mut tally);
        }
        let inherited = std::mem::take(&mut tally.inherited);
        tally.errors.extend(inherited.admitted(self.report));
        if !tally.errors.is_empty() {
            return Err(tally.errors);
        }
        tally.settlements.apply_to(program);
        tally.record_plans(&mut program.declarations);
        Ok(())
    }

    fn count(&self, shapes: &ReaderShape, reader: FieldReader, tally: &mut Tally) {
        let program = shapes.program();
        let planned = self.plan(program, &reader).and_then(|plan| match plan {
            Some(plan) => tally.kept(shapes, &reader, plan),
            None => Ok(()),
        });
        if let Err(refusal) = planned {
            let refusals = self.refusals(program, &reader, refusal);
            let passed = refusal.passed_cause().map(|cause| RefusedRead {
                owner: reader.owner,
                field_trait: reader.trait_binding,
                cause,
            });
            match passed {
                Some(refused) if self.inherits_bound(&reader) => {
                    tally.inherited.hold(refused, refusals)
                }
                Some(refused) => tally.refuse(refused, refusals),
                None => tally.errors.extend(refusals),
            }
        }
    }

    fn inherits_bound(&self, reader: &FieldReader) -> bool {
        !reader.inferred_at.is_inferred() && !self.written.contains(reader.binding)
    }

    fn readers(program: &TypedProgram) -> Vec<FieldReader> {
        let readers = FieldReaders::of(program).into_iter();
        let reached_or_written =
            |reader: &FieldReader| !reader.inferred_at.is_inferred() || reader.read.is_concrete();
        readers
            .filter(reached_or_written)
            .filter(|reader| !program.ownership.field_copies.is_copied(reader.binding))
            .collect()
    }

    fn plan(
        &self,
        program: &TypedProgram,
        reader: &FieldReader,
    ) -> Result<Option<FieldTraitPlan>, WrittenRefusal> {
        let reads = ReachingReads::new(self.report, program).of(reader);
        let unreached = matches!(&reads, Ok(found) if found.distinct().is_empty());
        if !reader.read.is_concrete() && !unreached {
            return Err(WrittenRefusal::Read(Self::open_refusal(&reads)));
        }
        let reads = reads?;
        let mut plan: Option<FieldTraitPlan> = None;
        for reached in
            (reads.into_reads().into_iter()).filter(|reached| reached.read.read == reader.read)
        {
            let implementor = Type::Named(reached.owner, reached.arguments);
            let found = plan.get_or_insert_with(|| FieldTraitPlan {
                read: reached.read.read,
                kind: reached.read.kind,
                implementors: Vec::new(),
                changes: FieldChangePlan::default(),
            });
            if !found.implementors.contains(&implementor) {
                found.implementors.push(implementor);
            }
        }
        Ok(plan)
    }

    fn refusals(
        &self,
        program: &TypedProgram,
        reader: &FieldReader,
        refusal: WrittenRefusal,
    ) -> Diagnostics {
        let note = self.reads_note(program, reader, refusal);
        let definitions = (program.modules.iter()).flat_map(|module| &module.definitions);
        let refused = definitions.filter(|definition| definition.binding == reader.binding);
        refused
            .map(|definition| {
                let read = Self::first_read(&definition.value, reader).map(|label| label.span);
                let site = FieldReadSite::new(definition.span, read);
                match (reader.inferred_at.first(), &note) {
                    (Some(read), _) => InferredBoundProblems::new(&reader.field, read).unkept(
                        refusal,
                        Some(&InferredBoundProblems::shown_bound(reader, program)),
                    ),
                    (None, Some(note)) => {
                        FieldOwnerProblems::unkept(refusal, &reader.field, &site).with_note(note)
                    }
                    (None, None) => FieldOwnerProblems::unkept(refusal, &reader.field, &site),
                }
            })
            .collect()
    }

    fn open_refusal(reads: &Result<ReachingReadSet, WrittenRefusal>) -> ReadRefusal {
        match reads {
            Ok(found) if let Some(function) = found.function_refusal() => function,
            Ok(found) if found.differ() => ReadRefusal::Differing,
            _ => ReadRefusal::Open,
        }
    }

    fn reads_note(
        &self,
        program: &TypedProgram,
        reader: &FieldReader,
        refusal: WrittenRefusal,
    ) -> Option<String> {
        let reads = ReachingReads::new(self.report, program).of(reader).ok()?;
        let shown = reads.shown(program);
        match refusal {
            WrittenRefusal::Read(ReadRefusal::Open) => Some(RefusalWording::agreed_read(
                &reader.field,
                &shown.first()?.1,
            )),
            WrittenRefusal::Read(ReadRefusal::Differing) => {
                Some(RefusalWording::differing_reads(&reader.field, &shown))
            }
            _ => None,
        }
    }

    fn first_read<'e>(expr: &'e TypedExpr, reader: &FieldReader) -> Option<&'e FieldLabel> {
        if let TypedExprKind::Struct(TypedStructExpr::Field(value, label)) = &expr.kind
            && Unborrowed::of(&value.ty) == &Type::Generic(reader.owner)
            && label.name == reader.field
        {
            return Some(label);
        }
        (expr.children().into_iter()).find_map(|child| Self::first_read(child, reader))
    }
}

impl Tally {
    fn refuse(&mut self, refused: RefusedRead, refusals: Diagnostics) {
        self.inherited.record_source(refused);
        self.errors.extend(refusals);
    }

    fn kept(
        &mut self,
        shapes: &ReaderShape,
        reader: &FieldReader,
        mut plan: FieldTraitPlan,
    ) -> Result<(), WrittenRefusal> {
        if self.changing.contain(reader) {
            plan.changes = FieldChangePlan::of(reader.owner, plan.implementors.clone());
        }
        if let Some(refusal) = shapes.refusal(reader, &plan) {
            return Err(refusal);
        }
        if !reader.inferred_at.is_inferred() && shapes.copies_owner(&plan) {
            self.settlements.require_copy(reader.owner);
        }
        self.join(reader.trait_binding, plan)
    }

    fn join(
        &mut self,
        trait_binding: BindingId,
        plan: FieldTraitPlan,
    ) -> Result<(), WrittenRefusal> {
        let Some(known) = self.plans.get_mut(&trait_binding) else {
            self.plans.insert(trait_binding, plan);
            return Ok(());
        };
        if known.read != plan.read {
            return Err(WrittenRefusal::Read(ReadRefusal::Otherwise));
        }
        known.changes.join(plan.changes);
        for implementor in plan.implementors {
            if !known.implementors.contains(&implementor) {
                known.implementors.push(implementor);
            }
        }
        Ok(())
    }

    fn record_plans(self, declarations: &mut Declarations) {
        for (binding, plan) in self.plans {
            declarations.settle_field_trait(binding, plan);
        }
    }
}
