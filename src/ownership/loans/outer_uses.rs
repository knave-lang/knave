use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::body_uses::{BodyUse, BodyUses};
use super::capture_use::CaptureUse;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::TypedLambda;

#[derive(Default)]
pub struct OuterUses {
    collected: RefCell<FxHashMap<LambdaAddress, Rc<[CaptureUse]>>>,
}

impl OuterUses {
    pub fn of(&self, lambda: &TypedLambda) -> Rc<[CaptureUse]> {
        let address = LambdaAddress::of(lambda);
        if let Some(uses) = self.collected.borrow().get(&address) {
            return Rc::clone(uses);
        }
        let uses = self.collect(lambda);
        self.collected
            .borrow_mut()
            .insert(address, Rc::clone(&uses));
        uses
    }

    fn collect(&self, lambda: &TypedLambda) -> Rc<[CaptureUse]> {
        let BodyUses { uses, bound } = BodyUses::of(lambda);
        let mut outer = Vec::new();
        for used in uses {
            match used {
                BodyUse::Place(place) => outer.push(place),
                BodyUse::Closure(closure) => outer.extend(self.of(closure).iter().cloned()),
            }
        }
        outer.retain(|captured| !bound.contains(&captured.place.root()));
        outer.into()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::OuterUses;
    use crate::ownership::lambda_source::LambdaSource;

    struct UseFixture {
        source: LambdaSource,
        outer: OuterUses,
    }

    impl UseFixture {
        const NESTED_LAMBDAS: &str = "
            (defn main ()
              (local model \"Leaf\")
              (local describe (fn (make)
                (local label (fn (year) (println model make year)))
                (label 2024)))
              (describe \"Nissan\"))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::NESTED_LAMBDAS),
                outer: OuterUses::default(),
            }
        }

        fn names_used_by(&self, lambda: &str) -> Vec<&str> {
            let bindings = &self.source.program().bindings;
            self.outer
                .of(self.source.lambda(lambda))
                .iter()
                .map(|captured| bindings.get(captured.place.root()).name())
                .collect()
        }
    }

    #[test]
    fn a_closure_uses_what_it_and_its_nested_closures_read_from_outside_it() {
        let fixture = UseFixture::new();
        assert_eq!(fixture.names_used_by("describe"), ["model"]);
        assert_eq!(fixture.names_used_by("label"), ["model", "make"]);
    }

    #[test]
    fn collecting_a_closure_collects_each_closure_inside_it_once() {
        let fixture = UseFixture::new();
        fixture.names_used_by("describe");
        assert_eq!(fixture.outer.collected.borrow().len(), 2);
        let label = fixture.source.lambda("label");
        assert!(Rc::ptr_eq(
            &fixture.outer.of(label),
            &fixture.outer.of(label)
        ));
    }
}
