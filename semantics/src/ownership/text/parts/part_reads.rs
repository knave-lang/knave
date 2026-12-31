use super::{BorrowerFields, PairPart, PartFlows};
use crate::core::{FieldLabel, FieldSpelling, PairPosition};
use crate::ownership::text::construction_flows::ConstructionFlows;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_read::TextRead;
use crate::ownership::text::text_value::TextValue;
use crate::ownership::text::transfer::Transfer;
use crate::ownership::text::value_parts::ValueParts;
use crate::ownership::text::walk_context::WalkContext;
use crate::types::{Type, TypedArgument, TypedExpr};

#[derive(Default)]
pub struct PartReads {
    flows: PartFlows,
}

impl PartReads {
    pub fn read(
        &mut self,
        expr: &TypedExpr,
        (holder, holder_type, label): (&TextValue, &Type, &FieldLabel),
        context: &mut WalkContext<'_, '_>,
    ) -> TextValue {
        if let FieldSpelling::Pair(position) = label.spelling {
            return self.read_a_pair(expr, (holder, position), context);
        }
        let read = ConstructionFlows::new(context, expr).field_read(holder_type, label);
        self.flows.add_held_text(read.nodes().collect(), holder);
        read
    }

    fn read_a_pair(
        &mut self,
        expr: &TypedExpr,
        (pair, position): (&TextValue, PairPosition),
        context: &mut WalkContext<'_, '_>,
    ) -> TextValue {
        let slot = Slot::from(SlotOwner::PairPart(expr.span));
        let read = context.read(&slot, TextRead::of(expr, Transfer::Move));
        self.flows.add_a_pair(PairPart {
            slot,
            read: read.nodes().collect(),
            stored: ValueParts::of(pair).part(position.index(), expr.span),
            origin: context.scope().origin(),
        });
        read
    }

    pub fn add_a_call(
        &mut self,
        (call, result): (&TypedExpr, &TextValue),
        (arguments, values): (&[TypedArgument], &[TextValue]),
        context: &mut WalkContext<'_, '_>,
    ) {
        let lent = (arguments.iter().zip(values)).filter(|(argument, value)| {
            argument.value.ty.is_reference() && value.nodes().next().is_some()
        });
        for (argument, value) in lent {
            let in_borrowers = Self::text_in_borrowers(&call.ty, context);
            self.flows.add_held_text(in_borrowers, value);
            if Self::may_hold(&call.ty, argument.value.ty.referent()) {
                self.flows.add_held_text(result.nodes().collect(), value);
            }
        }
    }

    fn may_hold(result: &Type, lent: &Type) -> bool {
        (result.is_reference() && result.referent() == lent)
            || (result.parts().into_iter()).any(|part| Self::may_hold(part, lent))
    }

    pub fn add_a_result(&mut self, result: &Type, context: &mut WalkContext<'_, '_>) {
        let returned = Self::text_in_borrowers(result, context);
        for field in returned {
            self.flows.add_a_lent_field(field);
        }
    }

    fn text_in_borrowers(ty: &Type, context: &mut WalkContext<'_, '_>) -> Vec<NodeId> {
        let types = context.scope().program().types();
        (BorrowerFields::of(ty, types).into_iter())
            .map(|slot| context.node(slot))
            .collect()
    }

    pub fn into_flows(self) -> PartFlows {
        self.flows
    }
}
