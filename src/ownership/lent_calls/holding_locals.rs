use rustc_hash::FxHashMap;

use super::held_lends::HeldLends;
use crate::core::BindingId;
use crate::types::TypedBinder;

pub struct HoldingLocal<'p> {
    pub binder: &'p TypedBinder,
    pub held: HeldLends<'p>,
    pub is_assigned_each_turn: bool,
}

#[derive(Default)]
pub struct HoldingLocals<'p>(FxHashMap<BindingId, HoldingLocal<'p>>);

impl<'p> HoldingLocals<'p> {
    pub fn iter(&self) -> impl Iterator<Item = &HoldingLocal<'p>> {
        self.0.values()
    }

    pub fn held_by(&self, binding: BindingId) -> HeldLends<'p> {
        (self.0.get(&binding))
            .map(|local| local.held.clone())
            .unwrap_or_default()
    }

    pub fn size(&self) -> usize {
        let held: usize = self.iter().map(|local| local.held.size()).sum();
        self.0.len() + held
    }

    pub fn bind(&mut self, binder: &'p TypedBinder, held: HeldLends<'p>) {
        self.0
            .entry(binder.binding)
            .or_insert_with(|| HoldingLocal {
                binder,
                held: HeldLends::default(),
                is_assigned_each_turn: false,
            });
        self.store(binder.binding, held);
    }

    pub fn store(&mut self, target: BindingId, held: HeldLends<'p>) {
        if let Some(local) = self.0.get_mut(&target) {
            local.held = std::mem::take(&mut local.held).merged(held);
        }
    }

    pub fn assign_each_turn(&mut self, parameter: BindingId) {
        if let Some(local) = self.0.get_mut(&parameter) {
            local.is_assigned_each_turn = true;
        }
    }
}
