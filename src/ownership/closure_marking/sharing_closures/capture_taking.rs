use rustc_hash::FxHashSet;

use crate::core::{BindingId, ReferenceKind};
use crate::ownership::loans::{CaptureUse, CaptureUses, LoanPlace, TakenCaptures};
use crate::ownership::part_types::PartTypes;
use crate::types::{CopyRules, FieldPlace, Type, TypedLambda, TypedProgram};

pub struct CaptureTaking<'a> {
    copy: CopyRules<'a>,
    parts: PartTypes<'a>,
    destroyed: &'a FxHashSet<BindingId>,
}

impl<'a> CaptureTaking<'a> {
    pub fn new(program: &'a TypedProgram, destroyed: &'a FxHashSet<BindingId>) -> Self {
        Self {
            copy: CopyRules::new(&program.declarations, &program.generics),
            parts: PartTypes::new(program.declarations.types()),
            destroyed,
        }
    }

    pub fn of(&self, closure: &TypedLambda) -> TakenCaptures {
        let mut taken = TakenCaptures::default();
        for captured in CaptureUses::in_body_of(closure) {
            let root = captured.place.root();
            taken.roots.push(root);
            taken.places.extend(self.moved_by(&captured));
            if Self::is_changed(&captured) {
                taken.changed.push(root);
                taken.places.push(captured.place);
            }
        }
        taken
    }

    fn moved_by(&self, captured: &CaptureUse<'_>) -> Option<LoanPlace> {
        let holders = self.holders_along(&captured.read.field_place()?);
        let reached = (holders.iter())
            .position(Type::is_reference)
            .unwrap_or(holders.len() - 1);
        if self.copy.is_copy(&holders[reached]) {
            return None;
        }
        let undivided = (holders[..reached].iter()).position(|holder| self.is_undivided(holder));
        let taken_depth = undivided.unwrap_or(reached);
        Some(captured.place.clone().holder_at(taken_depth))
    }

    fn holders_along(&self, place: &FieldPlace<'_>) -> Vec<Type> {
        let mut holders = vec![place.root_type.clone()];
        for label in &place.path {
            let Some(part) = holders
                .last()
                .and_then(|holder| self.parts.at(holder, label))
            else {
                break;
            };
            holders.push(part);
        }
        holders
    }

    fn is_undivided(&self, holder: &Type) -> bool {
        matches!(holder, Type::Named(name, _) if self.destroyed.contains(name))
    }

    fn is_changed(captured: &CaptureUse<'_>) -> bool {
        captured.kind == ReferenceKind::Mutable
            || (captured.read.field_place())
                .is_some_and(|place| matches!(place.root_type, Type::Mut(..)))
    }
}
