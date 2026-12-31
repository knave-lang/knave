use super::call_target::CallTarget;
use super::need::Need;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::value_parts::ValueParts;
use super::walk_context::WalkContext;
use crate::types::{TypedExpr, TypedExprKind};

pub struct CallResultReads<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    call: &'c TypedExpr,
}

impl<'c, 'w, 'p> CallResultReads<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, call: &'c TypedExpr) -> Self {
        Self { context, call }
    }

    pub fn read(
        self,
        read: TextValue,
        (target, values): (&dyn CallTarget<'_>, &[TextValue]),
    ) -> TextValue {
        if read.sources().is_empty() {
            return read;
        }
        let per_call = Slot::from(SlotOwner::CallResult(self.context.scope().site(self.call)));
        self.context
            .receive(&per_call, &ValueParts::of(&read).top());
        for (index, value) in values.iter().enumerate() {
            let parameter = target.parameter(index).and_then(|slot| slot.parameter());
            if let Some(parameter) = parameter {
                let through = ValueParts::of(value)
                    .top()
                    .transferred(Transfer::Through(parameter));
                self.context.receive(&per_call, &through);
            }
        }
        let node = self.context.nodes().node(per_call);
        if self.runs_its_callee_in_place() {
            self.context.nodes().require(node, Need::Given);
            for (source, _, _) in read.sources() {
                if let Source::Slot(result) = source {
                    self.context.nodes().unite(node, *result);
                }
            }
        }
        read.nested().iter().fold(
            TextValue::from(Source::Slot(node), self.call.span),
            |value, (path, nested)| value.nesting(path.clone(), *nested),
        )
    }

    fn runs_its_callee_in_place(&self) -> bool {
        matches!(&self.call.kind, TypedExprKind::Call(callee, _) if matches!(callee.kind, TypedExprKind::Fn(_)))
    }
}
