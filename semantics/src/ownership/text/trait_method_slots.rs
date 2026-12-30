use super::function_slots::FunctionSlots;
use super::parameter_pins::ParameterPins;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::walk_context::WalkContext;
use crate::core::BindingId;
use crate::types::{Type, TypedLambda};

pub struct TraitMethodSlots<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    declared: BindingId,
}

impl<'c, 'w, 'p> TraitMethodSlots<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, declared: BindingId) -> Self {
        Self { context, declared }
    }

    pub fn share(self, body: BindingId, (lambda, result): (&TypedLambda, &Type)) {
        let receiver = self.context.scope().program().written().has_receiver(body);
        let parameters = lambda
            .params
            .iter()
            .map(|parameter| (SlotOwner::Parameter(parameter.binding), &parameter.ty))
            .collect();
        for parameter in lambda.params.iter().skip(usize::from(receiver)) {
            let owner = SlotOwner::Parameter(parameter.binding);
            ParameterPins::new(self.context).pin_declared(owner, parameter);
        }
        let slots = FunctionSlots::new(parameters, (SlotOwner::Result(body), result));
        for (path, own, _) in slots.positions() {
            if receiver && path.below(0).is_some() {
                continue;
            }
            let own = self.context.nodes().node(own);
            let shared = self
                .context
                .nodes()
                .node(Slot::new(SlotOwner::TraitMethod(self.declared), path));
            self.context.nodes().unite(own, shared);
        }
    }
}
