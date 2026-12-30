use crate::core::BindingId;
use crate::ownership::loan_slots::{SlotLinks, SlotMove, TracedPart};
use crate::ownership::loans::built_value_walk::BuiltValueWalk;
use crate::ownership::loans::destructors::DestructorReads;
use crate::ownership::loans::drops::{DropPlace, Fill, ValueEvent};
use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::point_id::PointId;
use crate::types::{TypedAssignment, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct AssignmentDrop<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    assignment: &'w TypedAssignment,
}

impl<'c, 'w> AssignmentDrop<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, assignment: &'w TypedAssignment) -> Self {
        Self { walk, assignment }
    }

    pub fn after(mut self, assigned: PointId, written: Holdings) -> PointId {
        let place = LoanPlace::of(&self.assignment.place().value);
        let Some(place) = place.filter(|_| self.reads().can_happen()) else {
            return assigned;
        };
        let end = self.walk.builder().join(&[assigned]);
        self.fill(&place, end, written);
        end
    }

    fn fill(&mut self, place: &LoanPlace, at: PointId, written: Holdings) {
        let whole = (place.whole_value()).filter(|_| self.assignment.path.is_the_whole_place());
        match whole {
            Some(value) => self.replace(value, at, written),
            None => self.fill_a_part(place.root(), at, written),
        }
    }

    fn replace(&mut self, value: BindingId, at: PointId, written: Holdings) {
        let place = &self.assignment.place().value;
        let replaced = &place.ty;
        let read =
            (self.reads().follow_the_drop_of(replaced)).then(|| self.reads().slots_of(replaced));
        let drops = &mut self.walk.builder().exits().drops;
        if let Some(read) = read {
            let dropped = ValueEvent::Dropped(DropPlace::Assignment(place.span));
            drops.events.record(value, dropped, at);
            drops.record_fill(Fill::whole(value, at, (written, read)));
        }
        drops.replaced.replace(value);
    }

    fn fill_a_part(&mut self, root: BindingId, at: PointId, written: Holdings) {
        let place = &self.assignment.place().value;
        let holder = Self::holder_of(place);
        if !self.reads().follow_the_drop_of(&holder.ty) {
            return;
        }
        let moved = written.moved(&self.links_into_the_holder_of(place));
        let filled = (moved, self.reads().slots_of(&holder.ty));
        let drops = &mut self.walk.builder().exits().drops;
        drops.record_fill(Fill::part(root, at, filled));
    }

    fn holder_of(place: &TypedExpr) -> &TypedExpr {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => Self::holder_of(owner),
            _ => place,
        }
    }

    fn links_into_the_holder_of(&self, place: &TypedExpr) -> SlotLinks {
        let values = self.walk.rules().values();
        if (values.fields()).reads_through_a_stored_reference(place) {
            return SlotLinks::everywhere();
        }
        let into_place = BuiltValueWalk::into_item(place.ty.referent(), &self.assignment.path);
        into_place.then(&self.links_out_of(place))
    }

    fn links_out_of(&self, place: &TypedExpr) -> SlotLinks {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &place.kind else {
            return SlotMove::STAY.into();
        };
        let field = (self.walk.rules().values()).moves_of(TracedPart::FieldOf(&owner.ty, label));
        field.built().then(&self.links_out_of(owner))
    }

    fn reads(&self) -> &'w DestructorReads<'w> {
        &self.walk.rules().types().destructor_reads
    }
}
