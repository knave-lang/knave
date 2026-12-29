use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::outlived_moves::OutlivedMoves;
use super::part_moves::PartMoves;
use super::slot::Slot;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use super::slot_origin::{SlotOrigin, TypeSlot};
use super::slot_step::SlotStep;
use super::type_slots::TypeSlots;
use crate::core::BindingId;
use crate::types::{EnumCases, GenericParam, Lifetime, Type, TypedProgram};

type PartKey = (BindingId, usize);

pub struct PartLinks<'p> {
    program: &'p TypedProgram,
    cases: EnumCases<'p>,
    slots: TypeSlots<'p>,
    known: RefCell<FxHashMap<PartKey, Rc<PartMoves>>>,
}

struct Holder<'d> {
    lifetimes: &'d [BindingId],
    params: &'d [GenericParam],
}

impl<'p> PartLinks<'p> {
    pub fn new(program: &'p TypedProgram, slots: TypeSlots<'p>) -> Self {
        Self {
            program,
            cases: EnumCases::new(program.declarations.types(), &program.bindings),
            slots,
            known: RefCell::default(),
        }
    }

    pub fn slots(&self) -> TypeSlots<'p> {
        self.slots
    }

    pub fn program(&self) -> &'p TypedProgram {
        self.program
    }

    pub fn variant_moves(&self, variant: BindingId, field: usize) -> Rc<PartMoves> {
        self.remembered((variant, field), || {
            let (definition, case) = self.cases.case(variant)?;
            let holder = Holder {
                lifetimes: &definition.lifetimes,
                params: &definition.params,
            };
            let payload = case.payload_types().get(field).copied()?;
            Some(holder.moves_of(&self.slots.of(payload)))
        })
    }

    pub fn field_moves(&self, structure: BindingId, name: &str) -> Rc<PartMoves> {
        let definition = self.program.declarations.types().structs().get(structure);
        let position = definition.and_then(|definition| {
            definition
                .fields
                .iter()
                .position(|(field, _)| **field == *name)
        });
        match position {
            Some(position) => self.field_moves_at(structure, position),
            None => Rc::new(PartMoves::everywhere()),
        }
    }

    pub fn field_moves_at(&self, structure: BindingId, position: usize) -> Rc<PartMoves> {
        self.remembered((structure, position), || {
            let definition = self.program.declarations.types().structs().get(structure)?;
            let holder = Holder {
                lifetimes: &definition.lifetimes,
                params: &definition.params,
            };
            let (_, field) = definition.fields.get(position)?;
            Some(holder.moves_of(&self.slots.of(field)))
        })
    }

    pub fn into_holder(&self, holder: &Type, declared: &Type) -> SlotLinks {
        let holder = self.holder(holder);
        holder.map_or_else(SlotLinks::everywhere, |holder| {
            holder.moves_of(&self.slots.of(declared)).built().clone()
        })
    }

    fn holder(&self, ty: &Type) -> Option<Holder<'p>> {
        let Type::Named(binding, _) = ty else {
            return None;
        };
        let of_a_struct = (self.program.declarations.types().structs().get(*binding))
            .map(|definition| (&definition.lifetimes, &definition.params));
        let of_an_enum = || {
            (self.cases.enumeration(*binding))
                .map(|definition| (&definition.lifetimes, &definition.params))
        };
        let (lifetimes, params) = of_a_struct.or_else(of_an_enum)?;
        Some(Holder { lifetimes, params })
    }

    fn remembered(&self, part: PartKey, find: impl FnOnce() -> Option<PartMoves>) -> Rc<PartMoves> {
        if let Some(known) = self.known.borrow().get(&part) {
            return Rc::clone(known);
        }
        let links = Rc::new(find().unwrap_or_else(PartMoves::everywhere));
        self.known.borrow_mut().insert(part, Rc::clone(&links));
        links
    }
}

impl Holder<'_> {
    fn moves_of(&self, part: &[TypeSlot]) -> PartMoves {
        let links: SlotLinks = part.iter().map(|held| self.link(held)).collect();
        let outlived = OutlivedMoves::new(part);
        PartMoves::from(links).building_also(
            outlived.onto_each_reference(&|reference| self.slot_of(reference.origin())),
        )
    }

    fn link(&self, held: &TypeSlot) -> SlotMove {
        let target = self.slot_of(held.origin());
        match held.origin() {
            SlotOrigin::Lifetime(_) | SlotOrigin::Generic(_) => {
                held.origin().moved(held.slot(), target)
            }
            _ => SlotMove::scattered(held.region(), target.path()),
        }
    }

    fn slot_of(&self, origin: SlotOrigin) -> Slot {
        let named = match origin {
            SlotOrigin::Generic(generic) => self
                .params
                .iter()
                .position(|param| param.id == generic)
                .map(SlotStep::Argument),
            SlotOrigin::Lifetime(Lifetime::Written(lifetime)) => self
                .lifetimes
                .iter()
                .position(|declared| *declared == lifetime)
                .map(SlotStep::Lifetime),
            _ => None,
        };
        Slot::TOP.step(named.unwrap_or(SlotStep::Unnamed))
    }
}

#[cfg(test)]
mod tests {
    use super::PartLinks;
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::type_slots::TypeSlots;
    use crate::ownership::loan_slots::{PartMoves, Slot, SlotStep};
    use crate::types::{TypedExprKind, TypedStructExpr};

    struct PartFixture {
        source: LambdaSource,
    }

    impl PartFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defstruct (boxed a) :size i64 :inner a)\n\n(defn main ()\n  (local built (->boxed :size 1 :inner 2))\n  (local wrapped (some 1)))",
                ),
            }
        }

        fn parts(&self) -> PartLinks<'_> {
            PartLinks::new(self.source.program(), TypeSlots::new(self.source.program()))
        }

        fn structure(&self) -> BindingId {
            match &self.source.bound("built").kind {
                TypedExprKind::Struct(TypedStructExpr::New(structure, _)) => *structure,
                _ => panic!("`built` is a struct"),
            }
        }

        fn variant(&self) -> BindingId {
            match &self.source.bound("wrapped").kind {
                TypedExprKind::Variant(variant, ..) => *variant,
                _ => panic!("`wrapped` is a variant"),
            }
        }

        fn carried(part: &PartMoves) -> Vec<Slot> {
            part.built().carry(Slot::REFERENT).collect()
        }

        fn in_the_first_argument() -> Slot {
            Slot::TOP
                .step(SlotStep::Argument(0))
                .step(SlotStep::Referent)
        }
    }

    #[test]
    fn a_generic_part_keeps_its_slots_beneath_its_type_argument() {
        let fixture = PartFixture::new();
        let parts = fixture.parts();
        let expected = [PartFixture::in_the_first_argument()];
        let payload = parts.variant_moves(fixture.variant(), 0);
        let field = parts.field_moves(fixture.structure(), "inner");
        assert_eq!(PartFixture::carried(&payload), expected);
        assert_eq!(PartFixture::carried(&field), expected);
    }

    #[test]
    fn a_field_that_holds_no_borrow_carries_nothing() {
        let fixture = PartFixture::new();
        let size = fixture.parts().field_moves(fixture.structure(), "size");
        assert!(size.built().is_empty());
    }

    #[test]
    fn an_unknown_part_can_be_anywhere() {
        let fixture = PartFixture::new();
        let parts = fixture.parts();
        let everywhere = PartMoves::everywhere();
        assert_eq!(*parts.variant_moves(fixture.variant(), 3), everywhere);
        assert_eq!(*parts.field_moves(fixture.structure(), "none"), everywhere);
        assert_eq!(*parts.field_moves_at(fixture.structure(), 9), everywhere);
    }
}
