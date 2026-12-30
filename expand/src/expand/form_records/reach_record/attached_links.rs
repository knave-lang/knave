use super::definers::Definers;
use super::failure_record::FailureRecord;
use super::outside_names::OutsideNames;
use super::writers::Writers;
use crate::core::BindingId;
use crate::expand::budget_arena::BudgetId;
use crate::expand::form_records::definition_reach::{DefinitionReach, ReachNode};

pub(super) struct AttachedLinks<'r> {
    pub(super) definers: &'r Definers,
    pub(super) writers: &'r Writers,
}

impl AttachedLinks<'_> {
    pub(super) fn link_subjects(
        &self,
        attached: &[(BindingId, BudgetId)],
        reach: &mut DefinitionReach,
    ) {
        for (subject, form) in attached {
            self.attach(*form, *subject, reach);
        }
    }

    pub(super) fn link_guesses(
        &self,
        failures: &FailureRecord,
        names: &OutsideNames<'_>,
        reach: &mut DefinitionReach,
    ) {
        for subject in self.definers.defined() {
            let name = names.name_in_the_module(subject).into_iter();
            for guesser in name.flat_map(|name| failures.guessers_of(name)) {
                self.attach(guesser, subject, reach);
            }
        }
    }

    fn attach(&self, attached: BudgetId, subject: BindingId, reach: &mut DefinitionReach) {
        let Some(ReachNode::Form(attached)) = self.writers.node(attached) else {
            return;
        };
        let definers = self.definers.of(subject);
        for definer in definers.filter_map(|definer| self.writers.node(definer)) {
            if let ReachNode::Form(definer) = definer {
                reach.attach(attached, definer);
            }
        }
    }
}
