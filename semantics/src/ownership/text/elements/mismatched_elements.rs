use rustc_hash::FxHashSet;

use crate::ownership::text::flow::Flow;
use crate::ownership::text::representation::Representation;
use crate::ownership::text::slot_classes::SlotClasses;
use crate::ownership::text::source::Source;
use crate::ownership::text::text_decision_table::TextDecisionTable;
use crate::ownership::text::transfer::Transfer;

pub struct MismatchedElements<'r, 'g> {
    classes: &'r SlotClasses<'g>,
    table: &'r TextDecisionTable<'g>,
}

impl<'r, 'g> MismatchedElements<'r, 'g> {
    pub fn new(classes: &'r SlotClasses<'g>, table: &'r TextDecisionTable<'g>) -> Self {
        Self { classes, table }
    }

    pub fn owned(&self) -> Vec<&'g Flow> {
        self.passed_as(&[Representation::Owned, Representation::Mixed])
    }

    pub fn lent(&self) -> Vec<&'g Flow> {
        self.passed_as(&[Representation::Lent, Representation::LentMixed])
    }

    fn passed_as(&self, representations: &[Representation]) -> Vec<&'g Flow> {
        let mut reported = FxHashSet::default();
        let elements = self.classes.graph().elements();
        (self.classes.graph().flows().iter().enumerate())
            .filter(|(index, _)| elements.are_passed_by(*index))
            .map(|(_, flow)| flow)
            .filter(|flow| self.table.takes_views(self.classes.class(flow.target)))
            .filter(|flow| {
                self.passed(flow)
                    .is_some_and(|passed| representations.contains(&passed))
            })
            .filter(|flow| reported.insert((flow.span, self.classes.class(flow.target))))
            .collect()
    }

    pub fn beside(&self, mismatched: &Flow) -> Option<&'g Flow> {
        let element = self.classes.class(mismatched.target);
        (self.classes.graph().flows().iter())
            .filter(|flow| self.classes.class(flow.target) == element)
            .find(|flow| {
                matches!(
                    self.passed(flow),
                    Some(Representation::View | Representation::StaticView)
                )
            })
    }

    fn passed(&self, flow: &Flow) -> Option<Representation> {
        match flow.source {
            Source::Slot(node) if flow.transfer != Transfer::View => {
                Some(self.table.of_class(self.classes.class(node)))
            }
            Source::Slot(_) | Source::Text(_) => None,
        }
    }
}
