use crate::diagnostic::Diagnostics;
use crate::ownership::lent_text_origin::LentTextOrigin;
use crate::ownership::text::elements::mismatched_elements::MismatchedElements;
use crate::ownership::text::flow::Flow;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::reaching_text::ReachingText;
use crate::ownership::text::refusal::{Refusal, RefusalCause};
use crate::ownership::text::refusals::element_text_problems::{
    ElementTextProblems, MismatchedElement,
};
use crate::ownership::text::refusals::refused_value::RefusedValue;
use crate::ownership::text::refusals::stored_text_problems::{
    RefusedText, StoredTextProblems, TextOwner,
};
use crate::ownership::text::refusals::text_owners::TextOwners;
use crate::ownership::text::representation::Representation;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_classes::SlotClasses;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::source::Source;
use crate::ownership::text::text_decision_table::TextDecisionTable;
use crate::ownership::text::text_facts::TextFacts;
use crate::ownership::text::text_names::TextNames;
use crate::ownership::text::transfer::Transfer;
use crate::source::Span;

pub struct RefusedTexts<'r, 'g> {
    classes: &'r SlotClasses<'g>,
    facts: &'r TextFacts<'r, 'g>,
    table: &'r TextDecisionTable<'g>,
    names: TextNames<'r>,
}

impl<'r, 'g> RefusedTexts<'r, 'g> {
    pub fn new(
        (classes, facts): (&'r SlotClasses<'g>, &'r TextFacts<'r, 'g>),
        table: &'r TextDecisionTable<'g>,
        names: TextNames<'r>,
    ) -> Self {
        Self {
            classes,
            facts,
            table,
            names,
        }
    }

    pub fn diagnostics(&self, refusals: &[Refusal<'g>]) -> Diagnostics {
        let ruled = (refusals.iter()).filter(|refusal| refusal.cause == RefusalCause::Rule);
        let mut diagnostics = Diagnostics::default();
        let refused = RefusedText::told_once(ruled.map(|refusal| self.refused(refusal)));
        for text in &refused {
            diagnostics.push(StoredTextProblems::needs_owned_text(text));
        }
        let is_refused = |views: &Flow| refused.iter().any(|text| text.span == views.span);
        let mismatched = MismatchedElements::new(self.classes, self.table);
        for flow in mismatched.owned() {
            let beside = mismatched.beside(flow);
            if beside.is_some_and(is_refused) {
                continue;
            }
            let element = self.mismatched(flow, beside);
            diagnostics.push(ElementTextProblems::owned_beside_views(&element));
        }
        for flow in mismatched.lent() {
            let element = self.mismatched(flow, mismatched.beside(flow));
            diagnostics.push(ElementTextProblems::lent_beside_views(&element));
        }
        diagnostics.distinct()
    }

    fn refused(
        &self,
        Refusal {
            flow, needed_by, ..
        }: &Refusal<'g>,
    ) -> RefusedText<'_> {
        let target = self.classes.class(*needed_by);
        RefusedText {
            span: flow.span,
            value: RefusedValue {
                arriving: self.facts.arriving(flow),
                origin: self.origin(flow, target),
            },
            owner: self.owner(target, flow.span),
        }
    }

    fn origin(&self, flow: &Flow, target: NodeId) -> LentTextOrigin<'_> {
        let marks = self.classes.graph().elements().marks();
        let referred = (self.classes.members().nodes(target).iter())
            .any(|member| marks.are_referred_to_at(*member));
        if referred {
            LentTextOrigin::BehindAReference
        } else {
            self.names.origin_at(flow.span)
        }
    }

    fn owner(&self, target: NodeId, refused: Span) -> TextOwner<'_> {
        TextOwners::new(self.classes.graph(), self.classes, self.table)
            .parameter(target, &self.names)
            .map_or_else(|| self.slot_owner(target, refused), TextOwner::Parameter)
    }

    fn slot_owner(&self, target: NodeId, refused: Span) -> TextOwner<'_> {
        let shown = self.shown_slot(target);
        let owned_by = (self.table.of_class(target) != Representation::Lent)
            .then(|| self.owning_value(target, refused))
            .flatten();
        if shown.is_none() && self.is_of_branches(target) {
            return TextOwner::Branches { owned: owned_by };
        }
        match self.call_of(target) {
            Some(call) if shown.is_none() && owned_by.is_none() && call != refused => {
                TextOwner::Call(call)
            }
            _ => TextOwner::Slot { shown, owned_by },
        }
    }

    fn is_of_branches(&self, target: NodeId) -> bool {
        (self.classes.members().slots(target))
            .any(|slot| matches!(slot.owner(), SlotOwner::Branches(_)))
    }

    fn call_of(&self, variable: NodeId) -> Option<Span> {
        (self.classes.members().slots(variable)).find_map(|slot| match slot.owner() {
            SlotOwner::Variable(call, _) => Some(call.span()),
            _ => None,
        })
    }

    fn mismatched(&self, flow: &Flow, beside: Option<&Flow>) -> MismatchedElement {
        let parameter = (self.classes.members())
            .slots(self.classes.class(flow.target))
            .find_map(|slot| match slot.owner() {
                SlotOwner::Parameter(binding) if !slot.is_whole() => Some(*binding),
                _ => None,
            })
            .map_or("items", |binding| self.names.name(binding));
        MismatchedElement {
            span: flow.span,
            parameter: parameter.to_string(),
            views: beside.map(|views| views.span),
            holder: self.names.holder_at(flow.span),
        }
    }

    fn owning_value(&self, class: NodeId, refused: Span) -> Option<Span> {
        let mut reached = vec![class];
        let mut next = 0;
        while let Some(class) = reached.get(next).copied() {
            if let Some(made) = self.owned_value(class, refused) {
                return Some(made);
            }
            for onward in self.classes_fed_by(class) {
                if !reached.contains(&onward) {
                    reached.push(onward);
                }
            }
            next += 1;
        }
        None
    }

    fn classes_fed_by(&self, class: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        (self.classes.graph().flows().iter())
            .filter(move |flow| {
                matches!(flow.source, Source::Slot(node) if self.classes.class(node) == class)
                    && flow.transfer == Transfer::Move
            })
            .map(|flow| self.classes.class(flow.target))
            .filter(|onward| self.table.of_class(*onward).takes_ownership())
    }

    fn owned_value(&self, class: NodeId, refused: Span) -> Option<Span> {
        (self.classes.graph().flows().iter())
            .filter(|flow| self.classes.class(flow.target) == class)
            .filter(|flow| !flow.origin.is_generated() && flow.span != refused)
            .find(|flow| self.facts.arriving(flow).is_only(ReachingText::OWNED))
            .map(|flow| flow.span)
    }

    fn shown_slot(&self, class: NodeId) -> Option<String> {
        (self.classes.members().slots(class)).find_map(|slot| self.shown(slot))
    }

    fn shown(&self, slot: &Slot) -> Option<String> {
        let owner = match slot.owner() {
            SlotOwner::Field(_, name) => format!("`:{name}`"),
            SlotOwner::Local(binding) | SlotOwner::Parameter(binding)
                if !self.names.is_generated(*binding) =>
            {
                format!("`{}`", self.names.name(*binding))
            }
            SlotOwner::Result(function) => {
                format!("the result of `{}`", self.names.name(*function))
            }
            _ => return None,
        };
        Some(if slot.is_whole() {
            owner
        } else {
            format!("the text inside {owner}")
        })
    }
}
