use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_key::CopyKey;
use super::copy_pins::{CopyPins, SitePins, SitedType};
use super::copy_plan::CopyPlan;
use super::copy_site::CopySite;
use super::copy_sites::{CopySites, UsedFunction};
use super::copying_reader::CopyingReader;
use super::planned_copies::PlannedCopies;
use super::planned_copy::PlannedCopy;
use super::read_generics::ReadGenerics;
use super::site_copies::SiteCopies;
use super::site_readings::SiteReadings;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::pinning::InstantiationReport;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::rust_types::Pipelines;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(in crate::types) struct CopyPlanner<'p> {
    report: &'p InstantiationReport,
    program: &'p TypedProgram,
    readers: FxHashMap<BindingId, &'p TypedDefinition>,
    pins: FxHashMap<CopyKey, CopyPins>,
    pending: Vec<CopyKey>,
    sites: SiteCopies,
}

struct CopyCaller<'c, 'p> {
    definition: &'p TypedDefinition,
    copy: Option<&'c CopyKey>,
    known: FxHashMap<GenericId, Type>,
    unchecked_reads: Option<ReadGenerics>,
}

struct ReaderCall<'p> {
    reader: CopyingReader<'p>,
    declared: &'p Type,
    passed: Type,
}

impl CopyCaller<'_, '_> {
    fn loosest_key_at(&self, call: &ReaderCall, known: Option<CopyKey>) -> Option<CopyKey> {
        let is_settled = known.is_some() && call.passed.is_concrete();
        if is_settled || self.passes_an_unchecked_read_to(call.declared) {
            return known;
        }
        CopyKey::looser(known, call.reader.key_at(&call.passed))
    }

    fn passes_an_unchecked_read_to(&self, function: &Type) -> bool {
        (self.unchecked_reads.as_ref()).is_some_and(|reads| reads.fill_a_struct_passed_to(function))
    }
}

impl<'p> CopyPlanner<'p> {
    pub(in crate::types) fn new(
        report: &'p InstantiationReport,
        program: &'p TypedProgram,
        copying: &FxHashSet<BindingId>,
    ) -> Self {
        let readers = (ProgramDefinitions::new(program).iter())
            .filter(|definition| copying.contains(&definition.binding))
            .map(|definition| (definition.binding, definition));
        Self {
            report,
            program,
            readers: readers.collect(),
            pins: FxHashMap::default(),
            pending: Vec::new(),
            sites: SiteCopies::default(),
        }
    }

    pub(in crate::types) fn plan(mut self) -> CopyPlan {
        self.follow_callers();
        while let Some(key) = self.pending.pop() {
            self.follow_copy(&key);
        }
        let mut copies: Vec<PlannedCopy> = (self.pins.iter())
            .map(|(key, pins)| self.reader(key.reader()).copy(key.clone(), pins))
            .collect();
        copies.sort_by_cached_key(|copy| copy.key().declaration_order());
        let copying = self.readers.into_keys().collect();
        CopyPlan::new(copying, PlannedCopies::new(copies), self.sites)
    }

    fn follow_callers(&mut self) {
        let copies = self.program.ownership.field_copies.started();
        for definition in ProgramDefinitions::new(self.program).reached() {
            let copy = copies.key_of(definition.binding);
            if copy.is_none() && self.readers.contains_key(&definition.binding) {
                continue;
            }
            let single = self.report.one_type(definition.binding);
            let caller = CopyCaller {
                definition,
                copy,
                known: single.unwrap_or_default(),
                unchecked_reads: None,
            };
            self.follow(&caller, |_| true);
        }
    }

    fn follow_copy(&mut self, key: &CopyKey) {
        let mut known = self.reader(key.reader()).substitution(key);
        known.extend(self.pins[key].agreed());
        let differing = self.pins[key].differing();
        let caller = CopyCaller {
            definition: self.readers[&key.reader()],
            copy: Some(key),
            known,
            unchecked_reads: Some(self.reader(key.reader()).reads_from_fields().collect()),
        };
        self.follow(&caller, |generic| {
            generic.open_argument_position().is_some() || differing.contains(&generic)
        });
    }

    fn follow(&mut self, caller: &CopyCaller<'_, 'p>, varies: impl Fn(GenericId) -> bool) {
        let mut followed = SiteCopies::default();
        let mut readings = SiteReadings::default();
        let copies = self.program.ownership.field_copies.started();
        let pipelines = Pipelines::new(self.program.declarations.types().rust_types());
        for (type_text, used) in self.uses_in(caller.definition) {
            let function = copies.reader_of(used.function);
            if !self.readers.contains_key(&function) {
                continue;
            }
            let site = CopySite {
                caller: caller.copy.cloned(),
                type_text,
                reader: function,
                span: used.span,
            };
            let call = ReaderCall {
                reader: self.reader(function),
                declared: used.ty,
                passed: used.ty.substitute(&caller.known),
            };
            let known = self.taken_at(&site, readings.next(&site));
            let taken = caller.loosest_key_at(&call, known);
            let pins = SitePins::of(
                call.reader.pins_at(&call.passed),
                |passed| pipelines.may_hold_a_closure(passed),
                &varies,
            );
            if let Some(key) = &taken {
                self.add(key.clone(), pins.settled);
            }
            followed.record(site, taken.filter(|_| !pins.waits));
        }
        self.sites.complete(followed);
    }

    fn uses_in(
        &self,
        definition: &'p TypedDefinition,
    ) -> impl Iterator<Item = (Option<Span>, UsedFunction<'p>)> + use<'p> {
        let operands = self.program.type_texts.operands_of(definition.binding);
        let emitted = std::iter::once((None, &definition.value));
        let shown = operands
            .iter()
            .map(|operand| (Some(operand.form), &operand.value));
        (emitted.chain(shown)).flat_map(|(type_text, value)| {
            let uses = CopySites::of(value).into_iter();
            uses.map(move |used| (type_text, used))
        })
    }

    fn taken_at(&self, site: &CopySite, reading: usize) -> Option<CopyKey> {
        self.sites.taken_at(site, reading).cloned()
    }

    fn add(&mut self, key: CopyKey, site: FxHashMap<GenericId, SitedType>) {
        let changed = self.pins.entry(key.clone()).or_default().join(site);
        if changed {
            self.pending.push(key);
        }
    }

    fn reader(&self, reader: BindingId) -> CopyingReader<'p> {
        CopyingReader::new(self.program, self.readers[&reader])
    }
}
