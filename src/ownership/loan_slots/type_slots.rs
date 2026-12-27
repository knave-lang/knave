use std::iter;

use super::hidden_calls::HiddenCalls;
use super::part_detail::PartDetail;
use super::slot::Slot;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use super::slot_origin::{SlotOrigin, TypeSlot};
use super::slot_path::SlotPath;
use super::slot_step::SlotStep;
use crate::core::BindingId;
use crate::types::{DeclaredTypes, Lifetime, Pipelines, Type, TypedProgram};

#[derive(Clone, Copy)]
pub struct TypeSlots<'p> {
    program: &'p TypedProgram,
    pipelines: Pipelines<'p>,
    declared: DeclaredTypes<'p>,
    detail: PartDetail,
}

impl<'p> TypeSlots<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            declared: DeclaredTypes::new(program.declarations.types()),
            detail: PartDetail::Apart,
        }
    }

    pub fn undivided(program: &'p TypedProgram) -> Self {
        Self {
            detail: PartDetail::Whole,
            ..Self::new(program)
        }
    }

    pub fn tell_parts_apart(&self) -> bool {
        self.detail == PartDetail::Apart
    }

    pub fn detail(&self) -> PartDetail {
        self.detail
    }

    pub fn given_to_hidden_calls<'t>(&self, parameters: &[&'t Type]) -> Vec<SlotOrigin<'t>> {
        let calls = HiddenCalls::new(self.program.declarations.types());
        (parameters.iter())
            .flat_map(|parameter| calls.arguments_in(parameter))
            .flat_map(|argument| self.of(argument))
            .map(|slot| slot.origin)
            .collect()
    }

    pub fn of<'t>(&self, ty: &'t Type) -> Vec<TypeSlot<'t>> {
        let mut slots = Vec::new();
        self.collect(ty, Slot::exact(SlotPath::TOP), &mut slots);
        slots
    }

    pub fn outlived_by_references(&self, ty: &Type) -> SlotLinks {
        if !self.tell_parts_apart() {
            return SlotMove::STAY.into();
        }
        let slots = self.of(ty);
        let outlived = slots.iter().flat_map(|held| {
            (held.references_above(&slots))
                .map(|reference| SlotMove::landing(held.region(), reference.slot))
        });
        iter::once(SlotMove::STAY).chain(outlived).collect()
    }

    pub fn show_every_borrow(&self, ty: &Type) -> bool {
        let shows_its_borrow = |held: &TypeSlot<'_>| match held.origin {
            SlotOrigin::Lifetime(_) | SlotOrigin::Generic(_) => true,
            SlotOrigin::Function(_) | SlotOrigin::Captures => false,
        };
        self.tell_parts_apart() && self.of(ty).iter().all(shows_its_borrow)
    }

    fn collect<'t>(&self, ty: &'t Type, slot: Slot, slots: &mut Vec<TypeSlot<'t>>) {
        if self.declared.is_held_as_view(ty) {
            slots.push(TypeSlot {
                slot,
                origin: SlotOrigin::Lifetime(Lifetime::Elided),
            });
        }
        self.collect_behind(ty, slot, slots);
    }

    fn collect_behind<'t>(&self, ty: &'t Type, slot: Slot, slots: &mut Vec<TypeSlot<'t>>) {
        match ty {
            Type::Named(_, arguments) if self.program.is_box(ty) => {
                for content in arguments {
                    self.collect(content, slot, slots);
                }
            }
            Type::Named(binding, arguments) => {
                slots.extend(self.own_slots(ty, *binding, slot));
                for (argument, slot) in Self::steps_into(arguments, slot) {
                    self.collect(argument, slot, slots);
                }
            }
            Type::Ref(lifetime, referent) | Type::Mut(lifetime, referent) => {
                let origin = SlotOrigin::Lifetime(*lifetime);
                slots.push(TypeSlot { slot, origin });
                self.collect_behind(referent, slot.step(SlotStep::Referent), slots);
            }
            _ => slots.extend(Self::unlayered(ty).map(|origin| TypeSlot { slot, origin })),
        }
    }

    fn unlayered(ty: &Type) -> Option<SlotOrigin<'_>> {
        match ty {
            Type::Generic(generic) => Some(SlotOrigin::Generic(*generic)),
            Type::Function(..) => Some(SlotOrigin::Function(ty)),
            Type::TraitObject(_) => Some(SlotOrigin::Captures),
            _ => None,
        }
    }

    fn steps_into(arguments: &[Type], slot: Slot) -> impl Iterator<Item = (&Type, Slot)> {
        arguments
            .iter()
            .enumerate()
            .map(move |(index, argument)| (argument, slot.step(SlotStep::Argument(index))))
    }

    fn own_slots<'t>(&self, ty: &Type, binding: BindingId, slot: Slot) -> Vec<TypeSlot<'t>> {
        let unnamed = slot.step(SlotStep::Unnamed);
        if self.pipelines.is_pipeline(ty) {
            return vec![TypeSlot {
                slot: unnamed,
                origin: SlotOrigin::Captures,
            }];
        }
        if !self.program.has_lifetime_parameter(binding) {
            return Vec::new();
        }
        (0..self.written_lifetimes(binding))
            .map(|index| slot.step(SlotStep::Lifetime(index)))
            .chain([unnamed])
            .map(|slot| TypeSlot {
                slot,
                origin: SlotOrigin::Lifetime(Lifetime::Elided),
            })
            .collect()
    }

    fn written_lifetimes(&self, binding: BindingId) -> usize {
        let types = self.program.declarations.types();
        let of_a_struct = types
            .structs()
            .get(binding)
            .map(|definition| definition.lifetimes.len());
        let of_an_enum = || {
            types
                .enums()
                .get(binding)
                .map(|definition| definition.lifetimes.len())
        };
        of_a_struct.or_else(of_an_enum).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::TypeSlots;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::{Slot, SlotPath, SlotStep};

    #[test]
    fn a_box_holds_its_content_in_the_content_s_own_slots() {
        let source = LambdaSource::new(
            "(defn main ()\n  (local n 1)\n  (local content (some (ref n)))\n  (local boxed (box content)))",
        );
        let slots = TypeSlots::new(source.program());
        let of_the_box: Vec<Slot> = slots
            .of(&source.bound("boxed").ty)
            .iter()
            .map(|held| held.slot)
            .collect();
        let payload = Slot::exact(SlotPath::TOP).step(SlotStep::Argument(0));
        assert!(source.program().is_box(&source.bound("boxed").ty));
        assert_eq!(of_the_box, [payload]);
    }
}
