use std::rc::Rc;

use rustc_hash::{FxBuildHasher, FxHashSet};

use crate::core::{
    BindingArena, BindingId, BindingKind, CoreModule, Expr, ExprKind, Item, ItemKind, Lambda,
};
use crate::interpret::Closure;

pub struct CompileTimeRoots {
    ran: FxHashSet<BindingId>,
    named: FxHashSet<BindingId>,
    macros: Vec<(BindingId, Rc<Closure>)>,
}

impl CompileTimeRoots {
    pub fn new(
        ran: FxHashSet<BindingId>,
        named: FxHashSet<BindingId>,
        macros: Vec<(BindingId, Rc<Closure>)>,
    ) -> Self {
        Self { ran, named, macros }
    }

    pub fn define_macros_in(&self, modules: &mut [CoreModule], bindings: &BindingArena) {
        for (binding, closure) in &self.macros {
            let module = (modules.iter_mut())
                .find(|module| bindings.get(*binding).kind() == BindingKind::Macro(module.id))
                .expect("a compiled macro's module is expanded");
            let item = Self::macro_definition(*binding, &closure.lambda, bindings);
            module.items.push(item);
        }
    }

    fn macro_definition(binding: BindingId, lambda: &Rc<Lambda>, bindings: &BindingArena) -> Item {
        let span = (bindings.get(binding).span()).expect("a macro is written in a source");
        let value = Expr::new(ExprKind::Fn(Rc::clone(lambda)), span);
        Item {
            kind: ItemKind::Def(binding, Rc::new(value)),
            span,
            hidden: false,
        }
    }

    pub fn ran_where(&self, selects: impl Fn(BindingId) -> bool) -> FxHashSet<BindingId> {
        let mut selected = FxHashSet::with_capacity_and_hasher(self.ran.len(), FxBuildHasher);
        selected.extend(self.ran.iter().copied().filter(|binding| selects(*binding)));
        selected
    }

    pub fn contains(&self, binding: BindingId) -> bool {
        self.ran.contains(&binding) || self.named.contains(&binding)
    }
}
