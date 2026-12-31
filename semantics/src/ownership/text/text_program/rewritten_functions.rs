use rustc_hash::FxHashSet;

use super::rewrite_search::RewriteSearch;
use crate::core::BindingId;
use crate::types::{TypedDefinition, TypedProgram};

pub struct RewrittenFunctions {
    included: FxHashSet<BindingId>,
}

impl RewrittenFunctions {
    pub fn of(program: &TypedProgram) -> Self {
        let methods = Self::method_bodies(program);
        let mut search = RewriteSearch::default();
        for definition in (program.modules.iter()).flat_map(|module| &module.definitions) {
            if methods.contains(&definition.binding) {
                search.method_body(definition);
            } else {
                search.function(definition);
            }
        }
        Self {
            included: search.filled(),
        }
    }

    pub fn include(&self, definition: &TypedDefinition) -> bool {
        self.included.contains(&definition.binding)
    }

    fn method_bodies(program: &TypedProgram) -> FxHashSet<BindingId> {
        let traits = program.declarations.traits();
        let implemented = (traits.impls().iter())
            .flat_map(|implementation| &implementation.methods)
            .map(|method| method.binding);
        let defaults = (traits.definitions().iter())
            .flat_map(|definition| &definition.methods)
            .flat_map(|method| method.default.into_iter().chain([method.binding]));
        implemented.chain(defaults).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::RewrittenFunctions;
    use crate::typed_fixtures::TypedProgramFixture;

    struct Searched {
        fixture: TypedProgramFixture,
        functions: RewrittenFunctions,
    }

    impl Searched {
        fn new(source: &str) -> Self {
            let fixture = TypedProgramFixture::new(source);
            let functions = RewrittenFunctions::of(fixture.program());
            Self { fixture, functions }
        }

        fn holds_text(&self, function: &str) -> bool {
            (self.functions).include(self.fixture.definition(function))
        }
    }

    #[test]
    fn a_function_of_numbers_holds_no_text() {
        let searched =
            Searched::new("(defn add (a b) (+ a b))\n(defn main () (println (add 1 2)))");
        assert!(!searched.holds_text("add"));
    }

    #[test]
    fn a_function_with_a_text_inside_its_body_holds_text() {
        let searched = Searched::new(
            "(defn width (n) (+ n (len \"ab\")))\n(defn main () (println (width 1)))",
        );
        assert!(searched.holds_text("width"));
    }

    #[test]
    fn a_caller_fills_a_type_parameter_with_text_through_another_function() {
        let searched = Searched::new(
            "(defn inner (x) x)\n(defn outer (x) (inner x))\n(defn main () (println (outer \"a\")))",
        );
        assert!(searched.holds_text("outer"));
        assert!(searched.holds_text("inner"));
    }

    #[test]
    fn a_type_parameter_that_every_caller_fills_with_numbers_holds_no_text() {
        let searched = Searched::new(
            "(defn inner (x) x)\n(defn outer (x) (inner x))\n(defn main () (println (outer 1)))",
        );
        assert!(!searched.holds_text("outer"));
        assert!(!searched.holds_text("inner"));
    }

    #[test]
    fn a_method_of_a_generic_implementor_may_hold_text() {
        let searched = Searched::new(
            "(deftrait keeps (keep (fn ((ref self) int) int)))\n(impl keeps (vec a) (keep (self n) n))\n(defn main () (println 1))",
        );
        assert!(searched.holds_text("keep"));
    }

    #[test]
    fn text_passes_through_every_function_between_a_caller_and_the_last_one() {
        let searched = Searched::new(
            "(defn inner (x) x)\n(defn middle (x) (inner x))\n(defn outer (x) (middle x))\n(defn main () (println (outer \"a\")))",
        );
        assert!(searched.holds_text("middle"));
        assert!(searched.holds_text("inner"));
    }
}
