use super::bound_locals::TakenPart;
use super::loan_slots::{
    AddedReference, CoercedReferences, FieldReads, PartSource, PatternLinks, SlotMove, TracedPart,
    WantedSlots,
};
use crate::core::{BindingId, FieldLabel};
use crate::types::{
    FieldOrder, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct HeldParts<'p> {
    fields: FieldReads<'p>,
}

type WantedPart<'e> = (&'e TypedExpr, WantedSlots);

impl<'p> HeldParts<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            fields: FieldReads::new(program),
        }
    }

    pub fn of<'e>(&self, holder: &'e TypedExpr, wanted: &WantedSlots) -> Vec<WantedPart<'e>> {
        match &holder.kind {
            TypedExprKind::Variant(variant, payloads, order) => {
                self.of_payloads((*variant, order), payloads, wanted)
            }
            TypedExprKind::Struct(TypedStructExpr::New(built, fields)) => {
                self.of_fields(*built, fields, wanted)
            }
            TypedExprKind::Struct(TypedStructExpr::Update(built, base, fields)) => {
                let mut parts = self.of_fields(*built, fields, wanted);
                parts.push((base, wanted.clone()));
                parts
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                vec![(owner, self.of_the_owner((owner, label), holder, wanted))]
            }
            TypedExprKind::Deref(reference) => {
                vec![(reference, self.behind_the_read(reference, holder, wanted))]
            }
            TypedExprKind::Try { value, .. } => {
                vec![(
                    value,
                    wanted.reaching(&SlotMove::OUT_OF_THE_FIRST_ARGUMENT.into()),
                )]
            }
            _ => Self::of_the_children(holder),
        }
    }

    pub fn reads_through_a_stored_reference(&self, read: &TypedExpr) -> bool {
        self.fields.reads_through_a_stored_reference(read)
    }

    fn reads_a_copy(&self, read: &TypedExpr) -> bool {
        self.fields.added_reference(read) == AddedReference::ToACopy
    }

    pub fn is_typed_with_an_unwritten_reference(&self, read: &TypedExpr) -> bool {
        self.reads_a_copy(read) || self.copies_through_a_stored_reference(read)
    }

    pub fn copies_through_a_stored_reference(&self, value: &TypedExpr) -> bool {
        matches!(&value.kind, TypedExprKind::Deref(reference) if self.reads_a_copy(reference))
    }

    pub fn reborrowed_read<'e>(&self, value: &'e TypedExpr) -> Option<&'e TypedExpr> {
        let TypedExprKind::Borrow(_, borrowed) = &value.kind else {
            return None;
        };
        match &borrowed.kind {
            TypedExprKind::Deref(read) => Some(&**read).filter(|read| self.reads_a_copy(read)),
            _ => None,
        }
    }

    pub fn of_the_match(
        &self,
        taken: TakenPart,
        name: &TypedExpr,
        wanted: &WantedSlots,
    ) -> WantedSlots {
        let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = name.kind else {
            return WantedSlots::all();
        };
        let patterns = PatternLinks::new(self.fields.parts().program(), &self.fields);
        (Self::coerced_by_the_name(taken, (binding, &name.ty)).behind(wanted))
            .reaching(&patterns.to_binder(taken, binding))
    }

    fn coerced_by_the_name(
        taken: TakenPart,
        (binding, read_as): (BindingId, &Type),
    ) -> CoercedReferences {
        (taken.pattern.binders().into_iter())
            .find(|binder| binder.binding == binding)
            .map_or(CoercedReferences::NONE, |binder| {
                CoercedReferences::between(&binder.ty, read_as)
            })
    }

    fn behind_the_read(
        &self,
        reference: &TypedExpr,
        holder: &TypedExpr,
        wanted: &WantedSlots,
    ) -> WantedSlots {
        let read = CoercedReferences::between(&reference.ty, &holder.ty);
        if self.reads_a_copy(reference) {
            read.behind(&wanted.reaching(&SlotMove::BENEATH_THE_TOP.into()))
        } else {
            read.behind(wanted)
        }
    }

    fn of_payloads<'e>(
        &self,
        (variant, order): (BindingId, &FieldOrder),
        payloads: &'e [TypedExpr],
        wanted: &WantedSlots,
    ) -> Vec<WantedPart<'e>> {
        payloads
            .iter()
            .enumerate()
            .map(|(written, payload)| {
                let field = order.field_of(written);
                let moves = self.fields.moves_of(TracedPart::Payload(variant, field));
                (payload, wanted.reaching(moves.built()))
            })
            .collect()
    }

    fn of_the_owner(
        &self,
        (owner, label): (&TypedExpr, &FieldLabel),
        read: &TypedExpr,
        wanted: &WantedSlots,
    ) -> WantedSlots {
        let stored = match self.fields.added_reference(read) {
            AddedReference::None => self.fields.coerced_references(read).behind(wanted),
            AddedReference::ToTheField => wanted.of_the_referent(),
            AddedReference::ToACopy => wanted.reaching(&SlotMove::INTO_A_REFERENCE.into()),
        };
        let moves = self.fields.moves_of(TracedPart::FieldOf(&owner.ty, label));
        let stored_references = self.fields.stored_references(owner).len();
        CoercedReferences::from(stored_references).behind(&stored.reaching(moves.read()))
    }

    fn of_the_children(holder: &TypedExpr) -> Vec<WantedPart<'_>> {
        holder
            .children()
            .into_iter()
            .map(|child| (child, WantedSlots::all()))
            .collect()
    }

    fn of_fields<'e>(
        &self,
        structure: BindingId,
        fields: &'e [(FieldLabel, TypedExpr)],
        wanted: &WantedSlots,
    ) -> Vec<WantedPart<'e>> {
        fields
            .iter()
            .map(|(label, value)| {
                let moves = (self.fields).moves_of(TracedPart::NamedField(structure, &label.name));
                (value, wanted.reaching(moves.built()))
            })
            .collect()
    }
}
