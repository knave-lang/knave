use std::cell::RefCell;

use rustc_hash::FxHashMap;

use super::binding_slots::BindingSlots;
use super::layers::coerced_layers::CoercedLayers;
use super::layers::reference_layers::ReferenceLayers;
use super::slot_types::SlotTypes;
use crate::core::BindingId;
use crate::ownership::text::text_position::TextPositions;
use crate::types::{Type, TypedBinder, TypedLambda};

pub struct RetypedBindings<'r, 'g> {
    slots: SlotTypes<'r, 'g>,
    owners: &'r BindingSlots,
    given: RefCell<FxHashMap<BindingId, Type>>,
    matched: RefCell<FxHashMap<BindingId, Type>>,
    checked: RefCell<FxHashMap<BindingId, Type>>,
    repeated: RefCell<Vec<RepeatedParameters>>,
}

#[derive(Clone, Default)]
pub struct RepeatedParameters {
    pub checked: Vec<Type>,
    pub settled: Vec<Type>,
}

impl<'r, 'g> RetypedBindings<'r, 'g> {
    pub fn new(slots: SlotTypes<'r, 'g>, owners: &'r BindingSlots) -> Self {
        Self {
            slots,
            owners,
            given: RefCell::default(),
            matched: RefCell::default(),
            checked: RefCell::default(),
            repeated: RefCell::default(),
        }
    }

    pub fn give(&self, given: impl IntoIterator<Item = (BindingId, Type)>) {
        self.given.borrow_mut().extend(given);
    }

    pub fn give_matched(&self, matched: impl IntoIterator<Item = (BindingId, Type)>) {
        self.matched.borrow_mut().extend(matched);
    }

    pub fn inside(&self, lambda: &mut TypedLambda, retype: impl FnOnce(&mut TypedLambda)) {
        self.enter(lambda);
        retype(lambda);
        self.repeated.borrow_mut().pop();
    }

    fn enter(&self, lambda: &mut TypedLambda) {
        let types = |lambda: &TypedLambda| {
            let types = lambda.params.iter().map(|parameter| parameter.ty.clone());
            types.collect()
        };
        let checked = types(lambda);
        (lambda.params.iter_mut()).for_each(|parameter| self.retype(parameter));
        let settled = types(lambda);
        let repeated = RepeatedParameters { checked, settled };
        self.repeated.borrow_mut().push(repeated);
    }

    pub fn repeated(&self) -> RepeatedParameters {
        self.repeated.borrow().last().cloned().unwrap_or_default()
    }

    pub fn retype(&self, binder: &mut TypedBinder) {
        let checked = (binder.binding, binder.ty.clone());
        self.checked.borrow_mut().extend([checked]);
        binder.ty = self.decided(binder.binding, &binder.ty);
    }

    pub fn read(&self, binding: BindingId, ty: &Type) -> Type {
        let dropped = CoercedLayers::between(self.checked.borrow().get(&binding), ty);
        dropped.off(&self.decided(binding, ty))
    }

    fn decided(&self, binding: BindingId, ty: &Type) -> Type {
        if !TextPositions::holds_text(ty) {
            return ty.clone();
        }
        if let Some(matched) = self.matched.borrow().get(&binding) {
            return matched.clone();
        }
        let Some(owner) = self.owners.owner(binding) else {
            return ty.clone();
        };
        let decided = self.slots.decided(owner, ty);
        match self.given.borrow().get(&binding) {
            Some(given) => ReferenceLayers::restored(&decided, given),
            None => decided,
        }
    }
}
