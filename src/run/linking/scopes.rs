use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::run::node::Capture;
use crate::types::TypedBinder;

#[derive(Default)]
pub struct Scopes {
    enclosing: Vec<FunctionScope>,
    current: FunctionScope,
}

#[derive(Default)]
struct FunctionScope {
    slots: FxHashMap<BindingId, usize>,
    captures: Vec<Capture>,
    count: usize,
}

pub struct ScopeLayout {
    pub slots: usize,
    pub captures: Vec<Capture>,
}

impl Scopes {
    pub fn enter(&mut self, parameters: &[TypedBinder]) {
        let enclosing = std::mem::take(&mut self.current);
        self.enclosing.push(enclosing);
        for parameter in parameters {
            self.bind(parameter.binding);
        }
    }

    pub fn leave(&mut self) -> ScopeLayout {
        let enclosing = self.enclosing.pop().unwrap_or_default();
        let left = std::mem::replace(&mut self.current, enclosing);
        ScopeLayout {
            slots: left.count,
            captures: left.captures,
        }
    }

    pub fn bind(&mut self, binding: BindingId) -> usize {
        self.current.bind(binding)
    }

    pub fn slot(&mut self, binding: BindingId) -> usize {
        Self::resolve(&mut self.current, &mut self.enclosing, binding)
    }

    fn resolve(
        scope: &mut FunctionScope,
        enclosing: &mut [FunctionScope],
        binding: BindingId,
    ) -> usize {
        if let Some(slot) = scope.slots.get(&binding) {
            return *slot;
        }
        let (nearest, further) =
            (enclosing.split_last_mut()).expect("a checked program binds each local before a use");
        let outer = Self::resolve(nearest, further, binding);
        let inner = scope.bind(binding);
        scope.captures.push(Capture { outer, inner });
        inner
    }
}

impl FunctionScope {
    fn bind(&mut self, binding: BindingId) -> usize {
        let slot = self.count;
        self.slots.insert(binding, slot);
        self.count += 1;
        slot
    }
}
