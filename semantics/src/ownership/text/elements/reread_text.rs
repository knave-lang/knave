use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_value::TextValue;
use crate::ownership::text::walk_context::WalkContext;
use crate::types::Type;

pub struct RereadText<'v> {
    values: &'v [TextValue],
}

impl<'v> RereadText<'v> {
    pub fn of(values: &'v [TextValue]) -> Self {
        Self { values }
    }

    pub fn is_decided_with_its_source(
        &self,
        read: &Type,
        context: &mut WalkContext<'_, '_>,
    ) -> bool {
        read.reference_depth() > 1 && !self.belongs_to_a_parameter(context)
    }

    fn belongs_to_a_parameter(&self, context: &mut WalkContext<'_, '_>) -> bool {
        let nodes = context.nodes();
        (self.values.iter())
            .flat_map(TextValue::nested)
            .any(|(_, node)| matches!(nodes.slot(*node).owner(), SlotOwner::Parameter(_)))
    }
}
