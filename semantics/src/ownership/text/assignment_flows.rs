use super::compound_queries::CompoundQueries;
use super::path_slots::PathSlots;
use super::place_writes::PlaceWrites;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::text_position::TextPositions;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::walk_context::WalkContext;
use crate::types::{Borrow, GenericId, Type, TypedAssignment, TypedExpr};

pub struct AssignmentFlows<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    write: &'c TypedExpr,
    assignment: &'c TypedAssignment,
}

impl<'c, 'w, 'p> AssignmentFlows<'c, 'w, 'p> {
    const PLACE_VARIABLE: usize = 0;

    pub fn new(
        context: &'c mut WalkContext<'w, 'p>,
        write: &'c TypedExpr,
        assignment: &'c TypedAssignment,
    ) -> Self {
        Self {
            context,
            write,
            assignment,
        }
    }

    pub fn value(mut self, values: &[TextValue]) -> TextValue {
        self.check_query(values);
        let changed = self.changed(&values[TypedAssignment::PLACE_POSITION]);
        let path = (self.assignment.path).map_keys(|position| values[*position].clone());
        let types = self.context.scope().program().types();
        let stored = PathSlots::new(&path, types).item_slot(changed);
        self.context.receive(&stored, &self.item(values));
        TextValue::default()
    }

    fn item(&self, values: &[TextValue]) -> TextValue {
        let position = self.assignment.value_position();
        let item = values[position].clone();
        match self.assignment.arguments[position].borrow {
            Borrow::Shared => item.transferred(Transfer::Refer),
            _ => item,
        }
    }

    fn check_query(&mut self, values: &[TextValue]) {
        let parameters = self.parameters();
        CompoundQueries::new(self.context, self.write).check(parameters, values);
    }

    fn changed(&mut self, place: &TextValue) -> Slot {
        if self.replaces_owned_text() {
            PlaceWrites::new(self.context, self.write).in_place(place);
            return Slot::from(SlotOwner::Written(self.context.scope().site(self.write)));
        }
        let changed = Slot::from(SlotOwner::Variable(
            self.context.scope().site(self.write),
            GenericId::new(Self::PLACE_VARIABLE),
        ));
        self.context.receive(&changed, place);
        changed
    }

    fn replaces_owned_text(&self) -> bool {
        self.assignment.path.is_the_whole_place()
            && (self.parameters().last()).is_some_and(TextPositions::is_owned_text)
    }

    fn parameters(&self) -> &'c [Type] {
        match &self.assignment.template.ty {
            Type::Function(_, parameters, _) => parameters,
            _ => unreachable!("a template of an assignment is a function"),
        }
    }
}
