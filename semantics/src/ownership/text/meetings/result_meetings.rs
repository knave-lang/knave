use crate::core::BindingId;
use crate::ownership::text::need::Need;
use crate::ownership::text::parameter_pins::ParameterPins;
use crate::ownership::text::return_targets::ReturnTarget;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_position::TextPositions;
use crate::ownership::text::text_value::TextValue;
use crate::ownership::text::walk_context::WalkContext;
use crate::types::{TypedControl, TypedExpr};

pub struct ResultMeetings<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
}

impl<'c, 'w, 'p> ResultMeetings<'c, 'w, 'p> {
    const COERCED_LAYERS: usize = 1;

    pub fn new(context: &'c mut WalkContext<'w, 'p>) -> Self {
        Self { context }
    }

    pub fn returned(self, function: BindingId, (result, value): (ReturnTarget, &TextValue)) {
        ParameterPins::new(self.context).pin_result(function);
        let slot = Slot::from(result.owner);
        self.context.receive(&slot, value);
        if result.ty.reference_depth() > Self::COERCED_LAYERS {
            let node = self.context.nodes().node(slot);
            self.context.nodes().require(node, Need::Given);
        }
    }

    pub fn branches(self, control: &TypedControl, (expr, value): (&TypedExpr, &TextValue)) {
        if control.results().len() > 1 && TextPositions::holds_text(&expr.ty) {
            let branches = SlotOwner::Branches(self.context.scope().site(expr));
            self.context.receive(&Slot::from(branches), value);
        }
    }
}
