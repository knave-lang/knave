mod budget_link;
mod case_record;
mod failure_record;
mod field_record;
mod given_names;
mod name_record;
mod open_names;
mod outside_names;
mod written_names;

use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::definition_reach::{DefinitionReach, ReachNode};
use crate::core::{BindingId, ModuleId};
use crate::expand::budget_arena::BudgetId;
use crate::reader::Form;
use crate::scope::{BindingTable, LoggedUse, RecordedUses, UseLog};
use crate::source::{SourceId, Span};
use budget_link::BudgetLink;
pub(in crate::expand) use case_record::{MatchedName, NameMeaning};
pub(in crate::expand) use given_names::{GivenFields, GivenNames};
use name_record::NameRecord;
pub use open_names::{OpenNames, PatternName};
pub(in crate::expand) use outside_names::OutsideNames;
pub(in crate::expand) use written_names::WrittenNames;

#[derive(Default)]
pub(in crate::expand) struct ReachRecord {
    uses: Option<Rc<UseLog>>,
    watched: Vec<SourceId>,
    current: BudgetId,
    writers: FxHashMap<BudgetId, Writer>,
    definers: FxHashMap<BindingId, Vec<BudgetId>>,
    names: NameRecord,
    named: FxHashMap<BudgetId, FxHashSet<LoggedUse>>,
    imported: Vec<(BudgetId, ModuleId)>,
    attached: Vec<(BindingId, BudgetId)>,
}

pub(in crate::expand) enum Written {
    Form(ModuleId, Span),
    Macro(BindingId),
}

pub(in crate::expand) enum Defined<'f> {
    Global(BindingId),
    Import(BindingId),
    FieldsOf(&'f Form),
    NamesOf(GivenNames),
    NamesOfImport(GivenNames),
}

pub(in crate::expand) enum Used<'n> {
    Field(&'n Rc<str>),
    Module(ModuleId),
    Unbound(&'n str),
    InPattern(MatchedName),
}

pub(in crate::expand) struct SurveyedReach {
    pub(in crate::expand) reach: DefinitionReach,
    pub(in crate::expand) open_names: OpenNames,
}

#[derive(Clone, Copy)]
enum Writer {
    Form(Span),
    Library(ModuleId),
    PartOf(BudgetId),
}

impl ReachRecord {
    pub(in crate::expand) fn watching(sources: &[SourceId]) -> Self {
        Self {
            uses: Some(Rc::default()),
            watched: sources.to_vec(),
            ..Self::default()
        }
    }

    pub(in crate::expand) fn switch(&mut self, budget: BudgetId, table: &mut BindingTable) {
        let Some(uses) = &self.uses else {
            return;
        };
        RecordedUses::of(table).log_to(uses);
        self.attribute_uses();
        self.current = budget;
    }

    pub(in crate::expand) fn begin(&mut self, written: Written) {
        if self.uses.is_none() {
            return;
        }
        if let Some(writer) = self.writer_of(written) {
            self.writers.insert(self.current, writer);
        }
    }

    pub(in crate::expand) fn define(&mut self, defined: Defined<'_>) {
        if self.uses.is_none() {
            return;
        }
        match defined {
            Defined::Import(_) | Defined::NamesOfImport(_) if !self.writes_a_watched_form() => {}
            Defined::Global(binding) | Defined::Import(binding) => self.add_definer(binding),
            Defined::FieldsOf(form) => self.names.declare_fields(form, self.current),
            Defined::NamesOf(names) => self.names.give(names, self.current),
            Defined::NamesOfImport(names) => {
                self.names.cases_mut().import(self.current);
                self.names.give(names, self.current);
            }
        }
    }

    pub(in crate::expand) fn note(&mut self, used: Used<'_>) {
        if self.uses.is_none() {
            return;
        }
        match used {
            Used::Field(name) => self.names.read_field(name, self.current),
            Used::Module(module) => self.imported.push((self.current, module)),
            Used::Unbound(name) => self.names.seek(name, self.current),
            Used::InPattern(name) => self.names.cases_mut().match_name(name, self.current),
        }
    }

    pub(in crate::expand) fn attach(&mut self, subjects: impl FnOnce() -> Vec<BindingId>) {
        if self.uses.is_some() {
            let form = self.current;
            let attached = subjects().into_iter().map(|subject| (subject, form));
            self.attached.extend(attached);
        }
    }

    pub(in crate::expand) fn into_reach(
        mut self,
        evaluation: BudgetId,
        outside: &OutsideNames<'_>,
    ) -> SurveyedReach {
        self.attribute_uses();
        self.seek_outside_names(outside);
        let mut reach = DefinitionReach::default();
        self.link_names(&mut reach, evaluation);
        self.link_written_names(&mut reach, evaluation);
        self.link_imports(&mut reach);
        self.link_attached(&mut reach);
        SurveyedReach {
            reach,
            open_names: self.open_names(evaluation),
        }
    }

    fn open_names(&self, evaluation: BudgetId) -> OpenNames {
        let user = |budget: BudgetId| self.user(budget, evaluation);
        let patterns = self.names.cases().patterns().iter();
        let importers = self.names.cases().importers().iter();
        OpenNames {
            patterns: patterns
                .filter_map(|(budget, matched)| {
                    Some(PatternName {
                        user: user(*budget)?,
                        name: Rc::clone(&matched.name),
                        binder: matched.binder(),
                    })
                })
                .collect(),
            importers: importers.copied().filter_map(user).collect(),
        }
    }

    fn writer_of(&self, written: Written) -> Option<Writer> {
        match written {
            Written::Form(_, form) if self.watched.contains(&form.source()) => {
                Some(Writer::Form(form))
            }
            Written::Form(module, _) => Some(Writer::Library(module)),
            Written::Macro(binding) => {
                let definer = self.definers.get(&binding)?.first()?;
                Some(Writer::PartOf(*definer))
            }
        }
    }

    fn writes_a_watched_form(&self) -> bool {
        matches!(self.writers.get(&self.current), Some(Writer::Form(_)))
    }

    fn add_definer(&mut self, binding: BindingId) {
        self.definers.entry(binding).or_default().push(self.current);
    }

    fn attribute_uses(&mut self) {
        let used = self.uses.as_ref().map(|uses| uses.take());
        let used = used.unwrap_or_default();
        if !used.is_empty() {
            self.named.entry(self.current).or_default().extend(used);
        }
    }

    fn seek_outside_names(&mut self, outside: &OutsideNames<'_>) {
        for (user, named) in &self.named {
            for name in named.iter().filter_map(|used| outside.name_of(used)) {
                self.names.seek(name, *user);
            }
        }
    }

    fn link_names(&self, reach: &mut DefinitionReach, evaluation: BudgetId) {
        for (budget, named) in &self.named {
            let Some(user) = self.user(*budget, evaluation) else {
                continue;
            };
            for definer in named.iter().flat_map(|used| self.definers_of(used.binding)) {
                reach.add_use(user, definer);
            }
        }
    }

    fn link_written_names(&self, reach: &mut DefinitionReach, evaluation: BudgetId) {
        for BudgetLink { user, giver } in self.names.links() {
            let user = self.user(user, evaluation);
            if let (Some(user), Some(definer)) = (user, self.writer_node(giver)) {
                reach.add_use(user, definer);
            }
        }
    }

    fn link_imports(&self, reach: &mut DefinitionReach) {
        for (importer, module) in &self.imported {
            if let Some(importer) = self.writer_node(*importer) {
                reach.add_use(importer, ReachNode::Library(*module));
            }
        }
    }

    fn link_attached(&self, reach: &mut DefinitionReach) {
        for (subject, budget) in &self.attached {
            let Some(ReachNode::Form(attached)) = self.writer_node(*budget) else {
                continue;
            };
            for definer in self.definers_of(*subject) {
                if let ReachNode::Form(definer) = definer {
                    reach.attach(attached, definer);
                }
            }
        }
    }

    fn user(&self, budget: BudgetId, evaluation: BudgetId) -> Option<ReachNode> {
        if budget == evaluation {
            return Some(ReachNode::Evaluation);
        }
        self.writer_node(budget)
            .filter(|writer| matches!(writer, ReachNode::Form(_)))
    }

    fn definers_of(&self, binding: BindingId) -> impl Iterator<Item = ReachNode> {
        let definers = self.definers.get(&binding).into_iter().flatten();
        definers.filter_map(|budget| self.writer_node(*budget))
    }

    fn writer_node(&self, budget: BudgetId) -> Option<ReachNode> {
        match self.writers.get(&budget)? {
            Writer::Form(span) => Some(ReachNode::Form(*span)),
            Writer::Library(module) => Some(ReachNode::Library(*module)),
            Writer::PartOf(whole) => self.writer_node(*whole),
        }
    }
}
