use super::attachment::Attachment;
use super::definers::Definers;
use super::outside_impl::OutsideImpl;
use super::outside_names::OutsideNames;
use super::writers::Writers;
use crate::core::BindingId;
use crate::expand::budget_arena::BudgetId;
use crate::expand::form_records::definition_reach::{DefinitionReach, ReachNode};
use crate::source::Span;

pub(super) struct AttachedLinks<'r> {
    pub(super) definers: &'r Definers,
    pub(super) writers: &'r Writers,
    pub(super) names: &'r OutsideNames<'r>,
    pub(super) uses: Vec<Span>,
}

impl AttachedLinks<'_> {
    pub(super) fn link(&self, attached: &[(Attachment, BudgetId)], reach: &mut DefinitionReach) {
        for (attachment, form) in attached {
            for subject in attachment.subjects() {
                self.attach(*form, subject, reach);
            }
            self.link_impl(attachment, *form, reach);
        }
    }

    fn link_impl(&self, attachment: &Attachment, form: BudgetId, reach: &mut DefinitionReach) {
        let Some(giver) = self.writers.node(form) else {
            return;
        };
        let outside = self.outside_impl_for(giver);
        if outside.may_be_given_by(attachment) {
            for import in &self.uses {
                reach.attach(giver, *import);
            }
        }
        if outside.is_of_no_known_type(attachment) {
            self.attach_each(form, |name| outside.is_own_type(name), reach);
        }
        if matches!(attachment, Attachment::ImplOfNoKnownTrait(_)) {
            self.attach_each(form, |name| outside.is_own_trait(name), reach);
        }
    }

    fn attach_each(
        &self,
        form: BudgetId,
        is_subject: impl Fn(BindingId) -> bool,
        reach: &mut DefinitionReach,
    ) {
        for subject in self.definers.defined().filter(|name| is_subject(*name)) {
            self.attach(form, subject, reach);
        }
    }

    fn outside_impl_for(&self, giver: ReachNode) -> OutsideImpl<'_> {
        let module = match giver {
            ReachNode::Library(library) => library,
            _ => self.names.module,
        };
        OutsideImpl {
            bindings: self.names.bindings,
            module,
        }
    }

    fn attach(&self, attached: BudgetId, subject: BindingId, reach: &mut DefinitionReach) {
        let Some(attached @ ReachNode::Form(_)) = self.writers.node(attached) else {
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
