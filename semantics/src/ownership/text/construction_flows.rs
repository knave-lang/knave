use super::fields::field_arguments::FieldArguments;
use super::fields::field_placement::FieldPlacement;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::text_read::TextRead;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::walk_context::WalkContext;
use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::types::{Type, TypedExpr};

pub struct ConstructionFlows<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    expr: &'c TypedExpr,
}

impl<'c, 'w, 'p> ConstructionFlows<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, expr: &'c TypedExpr) -> Self {
        Self { context, expr }
    }

    pub fn fields(
        self,
        structure: BindingId,
        base: &TextValue,
        fields: &[(&FieldLabel, TextValue)],
    ) -> TextValue {
        let owner = SlotOwner::Value(self.context.scope().site(self.expr));
        let built = Slot::from(owner.clone());
        self.context.receive(&built, base);
        for (label, value) in fields {
            let fields = self.context.scope().program().types().fields();
            let arguments = fields.arguments(structure, &label.name);
            let kept = FieldPlacement::new(&arguments).place(self.context, (&built, value));
            let field = SlotOwner::Field(structure, label.name.clone());
            self.context.receive(&Slot::from(field), &kept);
        }
        self.read(&owner, Transfer::Move)
    }

    pub fn field_read(self, (owner, ty): (&TextValue, &Type), label: &FieldLabel) -> TextValue {
        if let FieldSpelling::Pair(part) = label.spelling {
            let transfer = self.pair_part_transfer(ty, label);
            return FieldArguments::of_part(part).read(owner, (self.expr.span, transfer));
        }
        let types = self.context.scope().program().types();
        let Some((structure, _)) = types.fields().structure_of(ty) else {
            return self.trait_read(label);
        };
        let arguments = types.fields().arguments(structure, &label.name);
        let given = arguments.read(owner, (self.expr.span, Transfer::Refer));
        let field = SlotOwner::Field(structure, label.name.clone());
        given.merged(arguments.kept_by_the_field(&self.read(&field, Transfer::Refer)))
    }

    fn pair_part_transfer(&self, pair: &Type, part: &FieldLabel) -> Transfer {
        let types = self.context.scope().program().types();
        let held = types.fields().field_of(pair, part);
        if held.is_some_and(|held| held.reference_depth() < self.expr.ty.reference_depth()) {
            Transfer::Refer
        } else {
            Transfer::Move
        }
    }

    fn trait_read(self, label: &FieldLabel) -> TextValue {
        let types = self.context.scope().program().types();
        match types.fields().trait_owner(&label.name) {
            Some(owner) => {
                let field = SlotOwner::Field(owner, label.name.clone());
                self.read(&field, Transfer::Refer)
            }
            None => TextValue::default(),
        }
    }

    pub fn variant(self, variant: BindingId, payloads: &[(usize, TextValue)]) -> TextValue {
        let owner = SlotOwner::Value(self.context.scope().site(self.expr));
        let built = Slot::from(owner.clone());
        let declared = self.context.scope().program().types().payloads();
        for (field, value) in payloads {
            let arguments = declared.arguments(variant, *field);
            let kept = FieldPlacement::new(&arguments).place(self.context, (&built, value));
            if let Some((payload, _)) = declared.field(variant, *field) {
                self.context.receive(&Slot::from(payload), &kept);
            }
        }
        self.read(&owner, Transfer::Move)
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
