use std::rc::Rc;

use super::binding_depths::BindingDepths;
use crate::core::BindingId;

pub struct OwnBindings {
    depths: Rc<BindingDepths>,
    lambda_depth: usize,
}

impl OwnBindings {
    const OUTERMOST_LAMBDA_DEPTH: usize = 1;

    pub fn of_outermost_lambda(depths: &Rc<BindingDepths>) -> Self {
        Self {
            depths: Rc::clone(depths),
            lambda_depth: Self::OUTERMOST_LAMBDA_DEPTH,
        }
    }

    pub fn of_nested_lambda(&self) -> Self {
        Self {
            depths: Rc::clone(&self.depths),
            lambda_depth: self.lambda_depth + 1,
        }
    }

    pub fn contains(&self, binding: &BindingId) -> bool {
        self.depths.is_bound_within(*binding, self.lambda_depth)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::OwnBindings;
    use crate::ownership::binding_depths::BindingDepths;
    use crate::ownership::lambda_source::LambdaSource;

    struct OwnFixture {
        source: LambdaSource,
        depths: Rc<BindingDepths>,
    }

    impl OwnFixture {
        const NESTED_LAMBDAS: &str = "
            (defn main ()
              (local model \"Leaf\")
              (local describe (fn (make)
                (local label (fn (year) (local shown year) shown))
                (label 2024)))
              (describe \"Nissan\"))";

        fn new() -> Self {
            let source = LambdaSource::new(Self::NESTED_LAMBDAS);
            let depths = Rc::new(BindingDepths::of_program(source.program()));
            Self { source, depths }
        }

        fn owns(&self, own: &OwnBindings, name: &str) -> bool {
            own.contains(&self.source.binder(name).binding)
        }

        fn describe(&self) -> OwnBindings {
            OwnBindings::of_outermost_lambda(&self.depths).of_nested_lambda()
        }
    }

    #[test]
    fn an_outermost_lambda_owns_its_locals() {
        let fixture = OwnFixture::new();
        let main = OwnBindings::of_outermost_lambda(&fixture.depths);
        assert!(fixture.owns(&main, "model"));
    }

    #[test]
    fn a_lambda_owns_the_locals_of_each_lambda_inside_it() {
        let fixture = OwnFixture::new();
        let describe = fixture.describe();
        assert!(fixture.owns(&describe, "label"));
        assert!(fixture.owns(&describe, "shown"));
    }

    #[test]
    fn a_lambda_does_not_own_the_locals_of_its_enclosing_lambda() {
        let fixture = OwnFixture::new();
        assert!(!fixture.owns(&fixture.describe(), "model"));
    }
}
