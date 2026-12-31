use super::fields::field_arguments::FieldArguments;
use super::fields::part_types::PartTypes;
use super::slot::Slot;
use super::slot_listing::SlotListing;
use super::slot_owner::SlotOwner;
use super::text_position::TextPositions;
use super::text_read::TextRead;
use super::text_types::TextTypes;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::walk_context::WalkContext;
use crate::core::BindingId;
use crate::types::{Type, TypedPattern, TypedPatternKind};

pub struct PatternFlows<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    matched: &'c Type,
}

impl<'c, 'w, 'p> PatternFlows<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, matched: &'c Type) -> Self {
        Self { context, matched }
    }

    pub fn bind_arm(
        mut self,
        listing: &mut SlotListing,
        pattern: &TypedPattern,
        value: &TextValue,
    ) {
        for binder in pattern.binders() {
            listing.list(&SlotOwner::Local(binder.binding), &binder.ty);
        }
        let matched = self.matched;
        self.bind(pattern, value, (matched, Transfer::Move));
    }

    fn bind(&mut self, pattern: &TypedPattern, value: &TextValue, (ty, outer): (&Type, Transfer)) {
        let transfer = if ty.is_reference() {
            Transfer::Refer
        } else {
            outer
        };
        match &pattern.kind {
            TypedPatternKind::Bind(binder) if TextPositions::holds_text(&binder.ty) => {
                let slot = Slot::from(SlotOwner::Local(binder.binding));
                self.context
                    .receive(&slot, &value.clone().transferred(outer));
            }
            TypedPatternKind::Variant(variant, parts) => {
                for (field, part) in parts.iter().enumerate() {
                    let (payload, part_type) = self.payload(*variant, field, (part, value, ty));
                    self.bind(part, &payload, (&part_type, transfer));
                }
            }
            TypedPatternKind::Struct(structure, parts) => {
                self.fields((*structure, parts), (value, ty), transfer)
            }
            _ => {}
        }
    }

    fn payload(
        &mut self,
        variant: BindingId,
        field: usize,
        (part, value, ty): (&TypedPattern, &TextValue, &Type),
    ) -> (TextValue, Type) {
        let payloads = self.context.scope().program().types().payloads();
        let Some((owner, declared)) = payloads.field(variant, field) else {
            return (TextValue::default(), Type::unit());
        };
        let arguments = payloads.arguments(variant, field);
        let given = arguments.read(value, (part.span, Transfer::Move));
        let kept = arguments.kept_by_the_field(&self.field(&owner, declared, part));
        let part_type = PartTypes::new(self.types(), ty).payload(variant, field);
        (given.merged(kept), part_type)
    }

    fn types(&self) -> TextTypes<'p> {
        self.context.scope().program().types()
    }

    fn fields(
        &mut self,
        (structure, parts): (BindingId, &[TypedPattern]),
        (matched, matched_type): (&TextValue, &Type),
        transfer: Transfer,
    ) {
        let program = self.context.scope().program();
        let declared = Type::Named(structure, Vec::new());
        let Some((_, definition)) = program.types().fields().structure_of(&declared) else {
            return;
        };
        let part_types = PartTypes::new(self.types(), matched_type).fields(structure);
        for (((name, ty), part), part_type) in definition.fields.iter().zip(parts).zip(part_types) {
            let owner = SlotOwner::Field(structure, name.clone());
            let arguments = FieldArguments::of(&definition.params, ty);
            let given = arguments.read(matched, (part.span, Transfer::Move));
            let kept = arguments.kept_by_the_field(&self.field(&owner, ty, part));
            self.bind(part, &given.merged(kept), (&part_type, transfer));
        }
    }

    fn field(&mut self, owner: &SlotOwner, ty: &Type, part: &TypedPattern) -> TextValue {
        let read = TextRead {
            ty,
            span: part.span,
            transfer: Transfer::Move,
        };
        self.context.read(&Slot::from(owner.clone()), read)
    }
}
