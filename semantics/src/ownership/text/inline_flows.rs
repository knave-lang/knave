use super::elements::reread_text::RereadText;
use super::node_id::NodeId;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_position::TextPositions;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::type_path::{PathParts, TypePath};
use super::value_parts::ValueParts;
use super::walk_context::WalkContext;
use crate::types::{PassedCall, Type, TypedExpr};

pub struct InlineFlows<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    call: &'c TypedExpr,
}

impl<'c, 'w, 'p> InlineFlows<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, call: &'c TypedExpr) -> Self {
        Self { context, call }
    }

    pub fn value(mut self, arguments: &[TextValue], queries: &[usize]) -> TextValue {
        let owner = SlotOwner::shared_text(self.context.scope().site(self.call));
        let variable = self.context.nodes().node(Slot::from(owner.clone()));
        let shared = arguments
            .iter()
            .enumerate()
            .filter(|(index, _)| !queries.contains(index))
            .map(|(_, argument)| argument);
        for argument in shared {
            self.context
                .receive(&Slot::from(owner.clone()), &ValueParts::of(argument).top());
            for (_, nested) in argument.nested() {
                self.context.nodes().unite(variable, *nested);
            }
        }
        self.result(variable, arguments)
    }

    pub fn view_elements(&mut self, arguments: &[TextValue]) {
        let rows = self.context.scope().program().types().text_views();
        if let Some(element) = self.only_element(arguments)
            && rows
                .over_generic_text()
                .viewing_reference_to(element, &self.call.ty)
                .is_some()
        {
            let shared = SlotOwner::shared_text(self.context.scope().site(self.call));
            let shared = self.context.nodes().node(Slot::from(shared));
            self.context.marks().view_only(shared);
        }
    }

    fn only_element(&self, values: &[TextValue]) -> Option<&'c Type> {
        let PassedCall { arguments, .. } = PassedCall::of(self.call)?;
        let mut elements = (arguments.iter().zip(values)).flat_map(|(argument, value)| {
            (value.nested().iter()).map(|(path, _)| PathParts::of(path).reach(&argument.value.ty))
        });
        let only = elements.next()?;
        elements.next().is_none().then_some(only)?
    }

    fn result(&mut self, variable: NodeId, arguments: &[TextValue]) -> TextValue {
        let mut value = TextValue::default();
        for position in TextPositions::of(&self.call.ty) {
            let transfer = if position.is_written_reference() {
                Transfer::Refer
            } else {
                Transfer::Move
            };
            let read =
                TextValue::from(Source::Slot(variable), self.call.span).transferred(transfer);
            if position.path.is_top() {
                value = value.merged(read);
            } else {
                let slot = Slot::new(
                    SlotOwner::Value(self.context.scope().site(self.call)),
                    position.path.clone(),
                );
                let node = self.context.nodes().node(slot.clone());
                if self.stores_an_argument_at(&position.path)
                    || self.rereads_text_at(&position.path, arguments)
                {
                    self.context.nodes().unite(variable, node);
                } else {
                    self.context.receive(&slot, &read);
                }
                value = value.nesting(position.path, node);
            }
        }
        value
    }

    fn rereads_text_at(&mut self, path: &TypePath, arguments: &[TextValue]) -> bool {
        (PathParts::of(path).reach(&self.call.ty)).is_some_and(|read| {
            RereadText::of(arguments).is_decided_with_its_source(read, self.context)
        })
    }

    fn holds(argument: &Type, stored: &Type) -> bool {
        argument == stored
            || !argument.is_reference()
                && (argument.parts().into_iter()).any(|part| Self::holds(part, stored))
    }

    fn stores_an_argument_at(&self, path: &TypePath) -> bool {
        let (Some(PassedCall { arguments, .. }), Some(stored)) = (
            PassedCall::of(self.call),
            PathParts::of(path).reach(&self.call.ty),
        ) else {
            return false;
        };
        let stored = stored.without_written_lifetimes();
        stored.is_reference()
            && (arguments.iter()).any(|argument| {
                Self::holds(&argument.value.ty.without_written_lifetimes(), &stored)
            })
    }
}
