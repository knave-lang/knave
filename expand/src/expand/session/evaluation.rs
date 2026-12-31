use rustc_hash::FxHashMap;

use super::ExpansionSession;
use crate::core::{ModuleId, ModulePath};
use crate::diagnostic::Diagnostics;
use crate::expand::budget_arena::BudgetId;
use crate::expand::documented_terms::DocumentedTerms;
use crate::expand::form_records::FormRecords;
use crate::expand::form_records::evaluated_forms::EvaluatedForms;
use crate::expand::form_records::kept_forms::{KeptForms, KeptNames};
use crate::expand::form_records::reach_record::{
    Attachment, OutsideNames, ReachRecord, SurveyedReach, SurveyedUses,
};
use crate::expand::form_records::recorded_inputs::{BoundName, LoadedModule, RecordedInputs};
use crate::expand::form_records::set_aside_forms::SetAsideForms;
use crate::expand::form_records::written_notes::{WrittenNote, WrittenNotes};
use crate::expand::{DefinitionReach, Expander, Program, ReachNode};
use crate::reader::Reader;
use crate::source::{SourceId, Span};

pub struct EvaluatedModule<'r> {
    pub path: ModulePath,
    pub sources: &'r [SourceId],
    pub evaluated: &'r [Span],
    pub set_aside: &'r [Span],
}

pub struct EvaluationSession<'s> {
    session: ExpansionSession<'s>,
    forms: Vec<Span>,
    module_errors: Diagnostics,
    evaluation: BudgetId,
}

pub struct EvaluationSurvey {
    forms: Vec<Span>,
    modules: FxHashMap<SourceId, ModuleId>,
    inputs: RecordedInputs,
    reached: SurveyedReach,
}

impl<'s> EvaluationSession<'s> {
    pub fn open(mut expander: Expander<'s>, module: EvaluatedModule<'_>) -> Self {
        let forms = Self::written_forms(&expander, module.sources);
        expander.records = Self::records(&module, &forms);
        let entry = expander.load_source_module(module.path, module.sources);
        let module_errors = expander.take_diagnostics();
        let evaluation = expander.form_budgets.open();
        expander.form_budgets.spend_from(evaluation);
        (expander.records.reach).switch(evaluation, &mut expander.tables.table);
        Self {
            session: ExpansionSession { expander, entry },
            forms,
            module_errors,
            evaluation,
        }
    }

    pub fn session(&mut self) -> &mut ExpansionSession<'s> {
        &mut self.session
    }

    pub fn finish(mut self) -> (Result<Program, Diagnostics>, EvaluationSurvey) {
        self.use_documented_terms();
        self.give_kept_names();
        let records = std::mem::take(&mut self.session.expander.records);
        let reached = (records.reach).into_reach(self.evaluation, &self.outside_names());
        let survey = EvaluationSurvey {
            forms: self.forms,
            modules: Self::modules(&self.session.expander),
            inputs: records.inputs,
            reached,
        };
        let session = self.session;
        let program = self
            .module_errors
            .into_result(())
            .and_then(|()| session.finish());
        (program, survey)
    }

    fn outside_names(&self) -> OutsideNames<'_> {
        let ExpansionSession { expander, entry } = &self.session;
        OutsideNames {
            bindings: &expander.tables.bindings,
            module: *entry,
            scopes: expander.modules.get(*entry).scopes(),
        }
    }

    fn use_documented_terms(&mut self) {
        let expander = &mut self.session.expander;
        let written = expander.records.notes.take();
        if written.is_empty() {
            return;
        }
        let Some(notes) = expander.docstring_notes() else {
            return;
        };
        for WrittenNote { writer, key, note } in written {
            if !notes.keys().contains(&&key) {
                continue;
            }
            if let Some(documented) = expander.noted_term(notes.noted_term(), note) {
                expander.spending(writer, |expander| {
                    let subjects = DocumentedTerms::NAMESPACES
                        .map(|namespace| expander.namespace_binding(&documented.term, namespace));
                    let subjects = || Attachment::Named(subjects.into_iter().flatten().collect());
                    expander.records.reach.attach(subjects);
                });
            }
        }
    }

    fn give_kept_names(&mut self) {
        let entry = self.session.entry;
        let expander = &mut self.session.expander;
        for kept in expander.records.forms.take() {
            let given = KeptNames::new(&expander.tables, entry).given_by(&kept);
            expander.spending(given.writer, |expander| {
                let reach = &mut expander.records.reach;
                reach.define(given.names);
                reach.attach(|| given.attachment);
            });
        }
    }

    fn modules(expander: &Expander<'_>) -> FxHashMap<SourceId, ModuleId> {
        let expanded = expander.tables.expanded.values();
        expanded.map(|module| (module.source, module.id)).collect()
    }

    fn records(module: &EvaluatedModule<'_>, forms: &[Span]) -> FormRecords {
        FormRecords {
            evaluated: EvaluatedForms::new(module.evaluated.iter().copied()),
            inputs: RecordedInputs::new(forms.to_vec()),
            reach: ReachRecord::watching(module.sources),
            set_aside: SetAsideForms::new(module.set_aside),
            notes: WrittenNotes::keeping(),
            forms: KeptForms::keeping(),
        }
    }

    fn written_forms(expander: &Expander<'_>, sources: &[SourceId]) -> Vec<Span> {
        sources
            .iter()
            .filter_map(|source| Reader::new(expander.sources.file(*source)).read().ok())
            .flatten()
            .map(|form| form.span())
            .collect()
    }
}

impl EvaluationSurvey {
    pub fn reach(&self) -> &DefinitionReach {
        &self.reached.reach
    }

    pub fn uses(&self) -> &SurveyedUses {
        &self.reached.uses
    }

    pub fn form_holding(&self, place: Span) -> Option<Span> {
        self.forms.iter().copied().find(|form| form.contains(place))
    }

    pub fn library_of(&self, place: Span) -> Option<ReachNode> {
        let module = self.modules.get(&place.source())?;
        Some(ReachNode::Library(*module))
    }

    pub fn forms(&self) -> &[Span] {
        &self.forms
    }

    pub fn loaded(&self) -> &[LoadedModule] {
        self.inputs.loaded()
    }

    pub fn names_bound_by(&self, form: Span) -> Vec<BoundName> {
        self.inputs.of(form).into_bound()
    }
}
