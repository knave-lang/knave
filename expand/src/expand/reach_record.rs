mod field_record;

use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::budget_arena::BudgetId;
use super::definition_reach::{DefinitionReach, ReachNode};
use crate::core::{BindingId, ModuleId};
use crate::reader::Form;
use crate::scope::{BindingTable, RecordedUses, UseLog};
use crate::source::{SourceId, Span};
use field_record::FieldRecord;

#[derive(Default)]
pub(super) struct ReachRecord {
    uses: Option<Rc<UseLog>>,
    watched: Vec<SourceId>,
    current: BudgetId,
    writers: FxHashMap<BudgetId, Writer>,
    definers: FxHashMap<BindingId, Vec<BudgetId>>,
    fields: FieldRecord,
    named: FxHashMap<BudgetId, FxHashSet<BindingId>>,
    imported: Vec<(BudgetId, ModuleId)>,
    attached: Vec<(BindingId, BudgetId)>,
}

pub(super) enum Written {
    Form(ModuleId, Span),
    Macro(BindingId),
}

pub(super) enum Defined<'f> {
    Global(BindingId),
    Import(BindingId),
    FieldsOf(&'f Form),
}

pub(super) enum Used<'n> {
    Field(&'n Rc<str>),
    Module(ModuleId),
}

#[derive(Clone, Copy)]
enum Writer {
    Form(Span),
    Library(ModuleId),
    PartOf(BudgetId),
}

impl ReachRecord {
    pub(super) fn watching(sources: &[SourceId]) -> Self {
        Self {
            uses: Some(Rc::default()),
            watched: sources.to_vec(),
            ..Self::default()
        }
    }

    pub(super) fn switch(&mut self, budget: BudgetId, table: &mut BindingTable) {
        let Some(uses) = &self.uses else {
            return;
        };
        RecordedUses::of(table).log_to(uses);
        self.attribute_uses();
        self.current = budget;
    }

    pub(super) fn begin(&mut self, written: Written) {
        if self.uses.is_none() {
            return;
        }
        if let Some(writer) = self.writer_of(written) {
            self.writers.insert(self.current, writer);
        }
    }

    pub(super) fn define(&mut self, defined: Defined<'_>) {
        if self.uses.is_none() {
            return;
        }
        match defined {
            Defined::Global(binding) => self.add_definer(binding),
            Defined::Import(binding) if self.writes_a_watched_form() => self.add_definer(binding),
            Defined::Import(_) => {}
            Defined::FieldsOf(form) => self.fields.declare(form, self.current),
        }
    }

    pub(super) fn note(&mut self, used: Used<'_>) {
        if self.uses.is_none() {
            return;
        }
        match used {
            Used::Field(name) => self.fields.read(name, self.current),
            Used::Module(module) => self.imported.push((self.current, module)),
        }
    }

    pub(super) fn attach(&mut self, subjects: impl FnOnce() -> Vec<BindingId>) {
        if self.uses.is_some() {
            let form = self.current;
            let attached = subjects().into_iter().map(|subject| (subject, form));
            self.attached.extend(attached);
        }
    }

    pub(super) fn into_reach(mut self, evaluation: BudgetId) -> DefinitionReach {
        self.attribute_uses();
        let mut reach = DefinitionReach::default();
        self.link_names(&mut reach, evaluation);
        self.link_fields(&mut reach, evaluation);
        self.link_imports(&mut reach);
        self.link_attached(&mut reach);
        reach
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

    fn link_names(&self, reach: &mut DefinitionReach, evaluation: BudgetId) {
        for (budget, named) in &self.named {
            let Some(user) = self.user(*budget, evaluation) else {
                continue;
            };
            for definer in named.iter().flat_map(|binding| self.definers_of(*binding)) {
                reach.add_use(user, definer);
            }
        }
    }

    fn link_fields(&self, reach: &mut DefinitionReach, evaluation: BudgetId) {
        for (reader, declarer) in self.fields.reads_of_one_declarer() {
            let user = self.user(reader, evaluation);
            if let (Some(user), Some(definer)) = (user, self.writer_node(declarer)) {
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

    fn definers_of(&self, binding: BindingId) -> Vec<ReachNode> {
        let nodes: Vec<ReachNode> = self
            .definers
            .get(&binding)
            .into_iter()
            .flatten()
            .filter_map(|budget| self.writer_node(*budget))
            .collect();
        let written = nodes
            .iter()
            .copied()
            .filter(|node| matches!(node, ReachNode::Form(_)));
        let written: Vec<ReachNode> = written.collect();
        if written.is_empty() { nodes } else { written }
    }

    fn writer_node(&self, budget: BudgetId) -> Option<ReachNode> {
        match self.writers.get(&budget)? {
            Writer::Form(span) => Some(ReachNode::Form(*span)),
            Writer::Library(module) => Some(ReachNode::Library(*module)),
            Writer::PartOf(whole) => self.writer_node(*whole),
        }
    }
}
