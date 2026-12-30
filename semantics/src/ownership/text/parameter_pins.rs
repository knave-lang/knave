use super::need::Need;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::text_position::TextPositions;
use super::walk_context::WalkContext;
use crate::core::BindingId;
use crate::types::{Type, TypedBinder};

pub struct ParameterPins<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
}

impl<'c, 'w, 'p> ParameterPins<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>) -> Self {
        Self { context }
    }

    pub fn pin_written(&mut self, owner: SlotOwner, binder: &TypedBinder) {
        if binder.written_view && self.context.scope().may_view(binder.binding) {
            let node = self.context.nodes().node(Slot::from(owner));
            self.context.nodes().require(node, Need::View);
        } else if binder.written_view || binder.annotated {
            self.pin_positions(owner, &binder.ty);
        }
    }

    fn pin_positions(&mut self, owner: SlotOwner, ty: &Type) {
        for position in TextPositions::written_out(ty) {
            if let Some(need) = Need::written(position.written) {
                let node = self
                    .context
                    .nodes()
                    .node(Slot::new(owner.clone(), position.path));
                self.context.nodes().require(node, need);
            }
        }
    }

    pub fn pin_result(&mut self, function: BindingId) {
        let program = self.context.scope().program();
        let written = (program.definitions().get(function))
            .and_then(|definition| definition.written_result.clone());
        if let Some(result) = written {
            self.pin_positions(SlotOwner::Result(function), &result);
        }
    }

    pub fn pin_declared(&mut self, owner: SlotOwner, binder: &TypedBinder) {
        if TypedBinder::signature_writes_a_view(&binder.ty) {
            self.pin_positions(owner, &binder.ty);
        }
    }
}
