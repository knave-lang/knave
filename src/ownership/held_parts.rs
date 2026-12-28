use super::bound_locals::TakenPart;
use super::loan_slots::{
    AddedReference, CoercedReferences, DeclaredParts, FieldReads, PartSource, PatternLinks,
    SlotMove, TracedPart, WantedSlots,
};
use crate::core::{BindingId, FieldLabel};
use crate::types::{
    FieldOrder, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct HeldParts<'p> {
    fields: FieldReads<'p>,
    built: DeclaredParts<'p>,
}

type WantedPart<'e> = (&'e TypedExpr, WantedSlots);

impl<'p> HeldParts<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            fields: FieldReads::new(program),
            built: DeclaredParts::new(program),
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
                let read = CoercedReferences::read_through(reference, holder);
                vec![(reference, read.behind(wanted))]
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

    pub fn of_the_match(
        &self,
        taken: TakenPart,
        binder: &TypedExpr,
        wanted: &WantedSlots,
    ) -> WantedSlots {
        let TypedExprKind::Leaf(TypedLeaf::Local(binder)) = binder.kind else {
            return WantedSlots::all();
        };
        let patterns = PatternLinks::new(self.fields.parts().program(), &self.fields);
        wanted.reaching(&patterns.to_binder(taken, binder))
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
                let coerced = self
                    .built
                    .coerced_into_the_payload((variant, field), payload);
                (payload, coerced.behind(&wanted.reaching(moves.built())))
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
            AddedReference::None => wanted.clone(),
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
                let coerced = self
                    .built
                    .coerced_into_the_field((structure, &label.name), value);
                (value, coerced.behind(&wanted.reaching(moves.built())))
            })
            .collect()
    }
}
