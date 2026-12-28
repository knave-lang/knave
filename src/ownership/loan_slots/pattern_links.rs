use std::cell::LazyCell;

use super::part_moves::PartMoves;
use super::part_source::{PartSource, TracedPart};
use super::place_links::PlaceLinks;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use crate::core::{BindingId, ReferenceKind};
use crate::ownership::bound_locals::TakenPart;
use crate::types::{EnumCases, Type, TypedBinder, TypedPattern, TypedPatternKind, TypedProgram};

pub struct PatternLinks<'r, 'p> {
    program: &'p TypedProgram,
    cases: EnumCases<'p>,
    parts: &'r dyn PartSource,
}

type BoundLinks<'w> = Vec<(&'w TypedBinder, SlotLinks)>;

struct Reached {
    links: PlaceLinks,
    through_hidden_references: SlotLinks,
    behind_a_reference: bool,
}

struct Matched {
    ty: Type,
    reached: Reached,
}

impl<'r, 'p> PatternLinks<'r, 'p> {
    pub fn new(program: &'p TypedProgram, parts: &'r dyn PartSource) -> Self {
        Self {
            program,
            cases: EnumCases::new(program.declarations.types(), &program.bindings),
            parts,
        }
    }

    pub fn of<'w>(&self, pattern: &'w TypedPattern, matched: &Type) -> BoundLinks<'w> {
        let reached = Reached {
            links: PlaceLinks::whole(),
            through_hidden_references: SlotLinks::default(),
            behind_a_reference: false,
        };
        self.bound(pattern, reached, &|| matched.clone())
    }

    pub fn to_binder(&self, taken: TakenPart, binder: BindingId) -> SlotLinks {
        self.of(taken.pattern, &taken.matched().ty)
            .into_iter()
            .find(|(bound, _)| bound.binding == binder)
            .map_or_else(SlotLinks::everywhere, |(_, links)| links)
    }

    fn bound<'w>(
        &self,
        pattern: &'w TypedPattern,
        reached: Reached,
        ty: &dyn Fn() -> Type,
    ) -> BoundLinks<'w> {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => vec![(binder, reached.bound())],
            TypedPatternKind::Variant(variant, parts) => {
                let matched = self.unboxed(Matched::behind_references(ty(), reached), *variant);
                let payload =
                    LazyCell::new(|| self.cases.payload_of(*variant, matched.arguments()));
                self.bound_parts(
                    parts,
                    |position| {
                        (matched.reached)
                            .part(&self.parts.moves_of(TracedPart::Payload(*variant, position)))
                    },
                    |position| payload.get(position).cloned(),
                )
            }
            TypedPatternKind::Struct(structure, parts) => {
                let matched = Matched::behind_references(ty(), reached);
                self.bound_parts(
                    parts,
                    |position| {
                        (matched.reached)
                            .part(&self.parts.moves_of(TracedPart::Field(*structure, position)))
                    },
                    |position| self.field_type(&matched, *structure, position),
                )
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => Vec::new(),
        }
    }

    fn bound_parts<'w>(
        &self,
        parts: &'w [TypedPattern],
        reached_at: impl Fn(usize) -> Reached,
        type_at: impl Fn(usize) -> Option<Type>,
    ) -> BoundLinks<'w> {
        (parts.iter().enumerate())
            .flat_map(|(position, part)| {
                let ty = || type_at(position).unwrap_or_else(Type::unit);
                self.bound(part, reached_at(position), &ty)
            })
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
                Matched::behind_references(ty, matched.reached)
            }
            _ => matched,
        }
    }

    fn field_type(&self, matched: &Matched, structure: BindingId, position: usize) -> Option<Type> {
        let structs = self.program.declarations.types().structs();
        let definition = structs.get(structure)?;
        let (_, field) = definition.fields.get(position)?;
        Some(definition.instantiated(field, matched.arguments()))
    }
}

impl Reached {
    fn bound(self) -> SlotLinks {
        let links = if self.behind_a_reference {
            self.links.borrowed()
        } else {
            self.links.read()
        };
        links.merged(self.through_hidden_references)
    }

    fn behind(self, kind: ReferenceKind) -> Self {
        Self {
            links: self.links.referent(kind),
            behind_a_reference: true,
            ..self
        }
    }

    fn part(&self, moves: &PartMoves) -> Self {
        let hidden = (self.links.clone().read()).then(&SlotMove::TOP_ONLY.into());
        Self {
            links: self.links.clone().part(moves.read()),
            through_hidden_references: self.through_hidden_references.clone().merged(hidden),
            ..*self
        }
    }
}

impl Matched {
    fn behind_references(ty: Type, reached: Reached) -> Self {
        match ty {
            Type::Ref(_, referent) => {
                Self::behind_references(*referent, reached.behind(ReferenceKind::Shared))
            }
            Type::Mut(_, referent) => {
                Self::behind_references(*referent, reached.behind(ReferenceKind::Mutable))
            }
            _ => Self { ty, reached },
        }
    }

    fn arguments(&self) -> &[Type] {
        match &self.ty {
            Type::Named(_, arguments) => arguments,
            _ => &[],
        }
    }
}
