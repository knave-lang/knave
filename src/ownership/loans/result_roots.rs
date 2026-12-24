use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::item_roots::ItemRoots;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::TypedLambda;

#[derive(Clone, Default)]
pub struct ResultRoots {
    found: Rc<RefCell<FxHashMap<LambdaAddress, Rc<ItemRoots>>>>,
}

impl ResultRoots {
    pub fn of(&self, lambda: &TypedLambda, find: impl FnOnce() -> ItemRoots) -> Rc<ItemRoots> {
        let address = LambdaAddress::of(lambda);
        if let Some(roots) = self.found.borrow().get(&address) {
            return Rc::clone(roots);
        }
        let roots = Rc::new(find());
        self.found.borrow_mut().insert(address, Rc::clone(&roots));
        roots
    }
}

#[cfg(test)]
mod tests {
    use super::{ItemRoots, ResultRoots};
    use crate::ownership::lambda_source::LambdaSource;

    #[test]
    fn the_roots_of_one_closure_are_found_once() {
        let source = LambdaSource::new(
            "(defn main ()\n  (local name (str \"a\"))\n  (local lend (fn () (ref name)))\n  (println (lend)))",
        );
        let lambda = source.lambda("lend");
        let shared = ResultRoots::default();
        shared.of(lambda, ItemRoots::default);
        shared
            .clone()
            .of(lambda, || panic!("the roots are already found"));
    }
}
