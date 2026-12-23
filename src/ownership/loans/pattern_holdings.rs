use super::holdings::Holdings;
use super::place_holdings::PlaceHoldings;
use crate::core::BindingId;
use crate::ownership::loan_slots::{PartLinks, SlotLinks};
use crate::types::{EnumCases, Type, TypedBinder, TypedPattern, TypedPatternKind, TypedProgram};

pub struct PatternHoldings<'r, 'p> {
    program: &'p TypedProgram,
    cases: EnumCases<'p>,
    parts: &'r PartLinks<'p>,
}

type BoundHoldings<'w> = Vec<(&'w TypedBinder, Holdings)>;

struct Matched {
    ty: Type,
    held: PlaceHoldings,
    behind_a_reference: bool,
}

impl<'r, 'p> PatternHoldings<'r, 'p> {
    pub fn new(program: &'p TypedProgram, parts: &'r PartLinks<'p>) -> Self {
        Self {
            program,
            cases: EnumCases::new(program),
            parts,
        }
    }

    pub fn of<'w>(
        &self,
        pattern: &'w TypedPattern,
        matched: &Type,
        held: &Holdings,
    ) -> BoundHoldings<'w> {
        if held.is_empty() {
            return pattern
                .binders()
                .into_iter()
                .map(|binder| (binder, Holdings::default()))
                .collect();
        }
        let matched = Matched {
            ty: matched.clone(),
            held: PlaceHoldings::from(held.clone()),
            behind_a_reference: false,
        };
        self.bound(pattern, matched)
    }

    fn bound<'w>(&self, pattern: &'w TypedPattern, matched: Matched) -> BoundHoldings<'w> {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => vec![(binder, matched.bound_to(binder))],
            TypedPatternKind::Variant(variant, parts) => {
                let matched = self.unboxed(matched.referent(), *variant);
                self.bound_parts(parts, |position| self.payload(&matched, *variant, position))
            }
            TypedPatternKind::Struct(structure, parts) => {
                let matched = matched.referent();
                self.bound_parts(parts, |position| self.field(&matched, *structure, position))
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => Vec::new(),
        }
    }

    fn bound_parts<'w>(
        &self,
        parts: &'w [TypedPattern],
        part_at: impl Fn(usize) -> Matched,
    ) -> BoundHoldings<'w> {
        parts
            .iter()
            .enumerate()
            .flat_map(|(position, part)| self.bound(part, part_at(position)))
            .collect()
    }

    fn unboxed(&self, matched: Matched, variant: BindingId) -> Matched {
        let Type::Named(owner, arguments) = &matched.ty else {
            return matched;
        };
        let is_the_enum = self.cases.owner_of(variant) == Some(*owner);
        match arguments.first() {
            Some(content) if !is_the_enum && self.program.is_box(&matched.ty) => {
                let ty = content.clone();
                Matched { ty, ..matched }.referent()
            }
            _ => matched,
        }
    }

    fn payload(&self, matched: &Matched, variant: BindingId, position: usize) -> Matched {
        let ty = self
            .cases
            .payload_of(variant, matched.arguments())
            .and_then(|payload| payload.into_iter().nth(position));
        let links = self.parts.variant_links(variant, position);
        matched.part(ty.unwrap_or_else(Type::unit), &links.reversed())
    }

    fn field(&self, matched: &Matched, structure: BindingId, position: usize) -> Matched {
        let structs = self.program.declarations.types().structs();
        let ty = structs.get(structure).and_then(|definition| {
            let (_, field) = definition.fields.get(position)?;
            Some(definition.instantiated(field, matched.arguments()))
        });
        let links = self.parts.field_links_at(structure, position);
        matched.part(ty.unwrap_or_else(Type::unit), &links.reversed())
    }
}

impl Matched {
    fn bound_to(self, binder: &TypedBinder) -> Holdings {
        if self.behind_a_reference && binder.ty.is_reference() {
            self.held.borrowed()
        } else {
            self.held.read()
        }
    }

    fn referent(self) -> Self {
        match self.ty {
            Type::Ref(_, referent) | Type::Mut(_, referent) => Self {
                ty: *referent,
                held: self.held.referent(),
                behind_a_reference: true,
            }
            .referent(),
            _ => self,
        }
    }

    fn arguments(&self) -> &[Type] {
        match &self.ty {
            Type::Named(_, arguments) => arguments,
            _ => &[],
        }
    }

    fn part(&self, ty: Type, links: &SlotLinks) -> Self {
        Self {
            ty,
            held: self.held.clone().part(links),
            behind_a_reference: self.behind_a_reference,
        }
    }
}
