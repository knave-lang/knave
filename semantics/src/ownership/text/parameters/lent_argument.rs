use crate::ownership::text::call_target::CallTarget;
use crate::ownership::text::function_slots::FunctionSlots;
use crate::ownership::text::need::Need;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::source::Source;
use crate::ownership::text::text_value::TextValue;
use crate::ownership::text::transfer::Transfer;
use crate::ownership::text::walk_context::WalkContext;
use crate::types::TypedExpr;

pub struct LentArgument<'v> {
    value: &'v TextValue,
    index: usize,
}

impl<'v> LentArgument<'v> {
    pub fn new(value: &'v TextValue, index: usize) -> Self {
        Self { value, index }
    }

    pub fn lend(
        &self,
        context: &mut WalkContext<'_, '_>,
        (target, call): (&dyn CallTarget<'_>, &TypedExpr),
    ) {
        for (source, transfer, _) in self.value.sources() {
            if let Source::Slot(place) = source
                && !Self::gives_a_view(*transfer)
            {
                context.nodes().require(*place, Need::Lendable);
            }
        }
        if let Some(owner) = target.owned_argument(context.scope().site(call)) {
            let argument = Slot::new(owner, FunctionSlots::parameter_path(self.index));
            context.receive(&argument, &self.value.clone().transferred(Transfer::Lend));
            let node = context.nodes().node(argument);
            context.nodes().require(node, Need::Lent);
        }
    }

    fn gives_a_view(transfer: Transfer) -> bool {
        matches!(transfer, Transfer::View | Transfer::Through(_))
    }
}
