use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::text_read::TextRead;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::type_path::TypePath;
use super::value_parts::ValueParts;
use super::walk_context::WalkContext;
use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::types::TypedExpr;

pub struct ConstructionFlows<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    expr: &'c TypedExpr,
}

impl<'c, 'w, 'p> ConstructionFlows<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, expr: &'c TypedExpr) -> Self {
        Self { context, expr }
    }

    pub fn fields(self, structure: BindingId, fields: &[(&FieldLabel, TextValue)]) -> TextValue {
        for (label, value) in fields {
            let owner = SlotOwner::Field(structure, label.name.clone());
            self.context.receive(&Slot::from(owner), value);
        }
        TextValue::default()
    }

    pub fn field_read(
        self,
        (owner, value): (&TypedExpr, &TextValue),
        label: &FieldLabel,
    ) -> TextValue {
        match self
            .context
            .scope()
            .program()
            .types()
            .structure_of(&owner.ty)
        {
            Some((structure, _)) => {
                let field = SlotOwner::Field(structure, label.name.clone());
                self.read(&field, Transfer::Refer)
            }
            None => self.pair_part((owner, value), label),
        }
    }

    fn pair_part(self, (pair, value): (&TypedExpr, &TextValue), label: &FieldLabel) -> TextValue {
        let FieldSpelling::Pair(position) = label.spelling else {
            return TextValue::default();
        };
        let transfer = if pair.ty.is_reference() {
            Transfer::Refer
        } else {
            Transfer::Move
        };
        ValueParts::of(value)
            .part(position.index(), self.expr.span)
            .transferred(transfer)
    }

    pub fn variant(self, variant: BindingId, payloads: &[(usize, TextValue)]) -> TextValue {
        for (field, value) in payloads {
            let slot = self.payload_slot(variant, *field);
            self.context.receive(&slot, value);
        }
        let value = SlotOwner::Value(self.expr.span);
        self.read(&value, Transfer::Move)
    }

    fn payload_slot(&self, variant: BindingId, field: usize) -> Slot {
        let payloads = self.context.scope().program().types().payloads();
        match payloads.argument(variant, field) {
            Some(argument) => Slot::new(
                SlotOwner::Value(self.expr.span),
                TypePath::default().child(argument),
            ),
            None => Slot::from(
                payloads
                    .field(variant, field)
                    .map(|(owner, _)| owner)
                    .expect("a built variant has a declared case"),
            ),
        }
    }

    fn read(self, owner: &SlotOwner, transfer: Transfer) -> TextValue {
        let read = TextRead {
            ty: &self.expr.ty,
            span: self.expr.span,
            transfer,
        };
        self.context.read(&Slot::from(owner.clone()), read)
    }
}
