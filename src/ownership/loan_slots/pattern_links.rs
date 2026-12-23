use super::part_links::PartLinks;
use super::place_links::PlaceLinks;
use super::slot_links::SlotLinks;
use crate::core::{BindingId, ReferenceKind};
use crate::ownership::bound_locals::TakenPart;
use crate::types::{EnumCases, Type, TypedBinder, TypedPattern, TypedPatternKind, TypedProgram};

pub struct PatternLinks<'r, 'p> {
    program: &'p TypedProgram,
    cases: EnumCases<'p>,
    parts: &'r PartLinks<'p>,
}

type BoundLinks<'w> = Vec<(&'w TypedBinder, SlotLinks)>;

struct Matched {
    ty: Type,
    links: PlaceLinks,
    behind_a_reference: bool,
}

impl<'r, 'p> PatternLinks<'r, 'p> {
    pub fn new(parts: &'r PartLinks<'p>) -> Self {
        let program = parts.program();
        Self {
            program,
            cases: EnumCases::new(program),
            parts,
        }
    }

    pub fn of<'w>(&self, pattern: &'w TypedPattern, matched: &Type) -> BoundLinks<'w> {
        let matched = Matched {
            ty: matched.clone(),
            links: PlaceLinks::whole(),
            behind_a_reference: false,
        };
        self.bound(pattern, matched)
    }

    pub fn to_binder(&self, taken: TakenPart, binder: BindingId) -> SlotLinks {
        self.of(taken.pattern, &taken.matched.ty)
            .into_iter()
            .find(|(bound, _)| bound.binding == binder)
            .map_or_else(SlotLinks::everywhere, |(_, links)| links)
    }

    fn bound<'w>(&self, pattern: &'w TypedPattern, matched: Matched) -> BoundLinks<'w> {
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
    ) -> BoundLinks<'w> {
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
    fn bound_to(self, binder: &TypedBinder) -> SlotLinks {
        if self.behind_a_reference && binder.ty.is_reference() {
            self.links.borrowed()
        } else {
            self.links.read()
        }
    }

    fn referent(self) -> Self {
        match self.ty {
            Type::Ref(_, referent) => {
                Self::behind(*referent, self.links.referent(ReferenceKind::Shared))
            }
            Type::Mut(_, referent) => {
                Self::behind(*referent, self.links.referent(ReferenceKind::Mutable))
            }
            _ => self,
        }
    }

    fn behind(referent: Type, links: PlaceLinks) -> Self {
        Self {
            ty: referent,
            links,
            behind_a_reference: true,
        }
        .referent()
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
            links: self.links.clone().part(links),
            behind_a_reference: self.behind_a_reference,
        }
    }
}
