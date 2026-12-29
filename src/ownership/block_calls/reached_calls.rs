use super::trait_method_callee::TraitMethodCallee;
use crate::core::{BindingId, TextOrigin};
use crate::ownership::changed_places::ChangedPlaces;
use crate::ownership::loans::LoanPlace;
use crate::ownership::subtree::Subtree;
use crate::types::{
    ClauseChoice, PassedCall, ProgramDefinitions, TypedDefinition, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct ReachedCalls<'p> {
    program: &'p TypedProgram,
}

impl<'p> ReachedCalls<'p> {
    pub(super) fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn are_all_in(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(leaf) => self.is_a_plain_leaf(leaf),
            TypedExprKind::Borrow(_, place)
            | TypedExprKind::Deref(place)
            | TypedExprKind::Struct(TypedStructExpr::Field(place, _)) => self.are_all_in(place),
            TypedExprKind::Call(callee, arguments) => {
                self.returns(callee)
                    && (arguments.iter()).all(|argument| self.are_all_in(&argument.value))
            }
            _ => false,
        }
    }

    pub(super) fn change(&self, value: &TypedExpr, lent: &LoanPlace) -> bool {
        (Subtree::of(value).into_iter())
            .filter(|part| self.is_a_function_call(part))
            .flat_map(ChangedPlaces::of)
            .filter_map(LoanPlace::of)
            .any(|changed| changed.overlaps(lent))
    }

    fn is_a_plain_leaf(&self, leaf: &TypedLeaf) -> bool {
        match leaf {
            TypedLeaf::Literal(_) | TypedLeaf::Local(_) => true,
            TypedLeaf::Global(binding, _) => self.holds_no_text(*binding),
            TypedLeaf::Rust(_) => false,
        }
    }

    fn holds_no_text(&self, binding: BindingId) -> bool {
        self.definition(binding).is_some_and(|definition| {
            !matches!(
                definition.value.kind,
                TypedExprKind::Leaf(TypedLeaf::Rust(_) | TypedLeaf::Global(..))
            )
        })
    }

    fn is_a_function_call(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| self.is_a_function(call.callee))
    }

    fn returns(&self, callee: &TypedExpr) -> bool {
        self.is_a_function(callee) || self.is_a_returning_prelude_template(callee)
    }

    fn is_a_function(&self, callee: &TypedExpr) -> bool {
        TraitMethodCallee::method(self.program, callee).is_some()
            || (self.called(callee))
                .is_some_and(|called| matches!(called.value.kind, TypedExprKind::Fn(_)))
    }

    fn is_a_returning_prelude_template(&self, callee: &TypedExpr) -> bool {
        self.is_a_prelude_template(callee)
            && ClauseChoice::new(self.program).read_selected_template(callee, false, |template| {
                !template.operation().may_exit_early()
            })
    }

    fn is_a_prelude_template(&self, callee: &TypedExpr) -> bool {
        self.called(callee).is_some_and(|called| {
            matches!(&called.value.kind, TypedExprKind::Leaf(TypedLeaf::Rust(template))
                if template.origin == TextOrigin::Embedded)
        })
    }

    fn called(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => self.definition(binding),
            _ => None,
        }
    }

    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        ProgramDefinitions::new(self.program).find(binding)
    }
}

#[cfg(test)]
mod tests {
    use super::ReachedCalls;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::LoanPlace;

    struct CallFixture {
        source: LambdaSource,
    }

    impl CallFixture {
        const DEFINITIONS: &'static str = "(defstruct bag :size int)\n(def limit 3)\n(def start (+ limit 1))\n(def alias said)\n(def clock (rust \"stop()\" int))\n(def stop (rust \"stop({0})\" (fn (int) int)))\n(deftrait growing (grow-by! (fn ((mut self) int) int)))\n(impl growing (vec int) (grow-by! (v n) (push! v n) n))\n(type said (fn (int) int))\n(defn said (n) n)\n(type more! (fn ((mut (vec int))) int))\n(defn more! (v) (push! v 1) 1)\n(type apply (fn ((fn (int) int)) int))\n(defn apply (f) (f 1))";
        const LOCALS: &'static str = "(local v (vec 1 2))\n  (local w (vec 1 2))\n  (local n 1)\n  (local r (ref n))\n  (local b (->bag 1))\n  (local add (fn (x) (+ x 1)))\n  (local lent v)";

        fn bound_to(value: &str) -> Self {
            Self {
                source: LambdaSource::new(&format!(
                    "{}\n(defn main ()\n  {}\n  (local value {value})\n  (println (len w) n))",
                    Self::DEFINITIONS,
                    Self::LOCALS
                )),
            }
        }

        fn are_all_reached(&self) -> bool {
            ReachedCalls::of(self.source.program()).are_all_in(self.source.bound("value"))
        }

        fn change_the_vector(&self) -> bool {
            let lent = LoanPlace::of(self.source.bound("lent")).expect("a local is a place");
            ReachedCalls::of(self.source.program()).change(self.source.bound("value"), &lent)
        }
    }

    #[test]
    fn a_value_of_plain_parts_reaches_each_of_its_calls() {
        for value in [
            "1",
            "n",
            "limit",
            "start",
            "(ref n)",
            "(deref r)",
            "(:size b)",
            "(said 1)",
            "(+ 1 (more! (mut v)))",
            "(said (said (len w)))",
            "(grow-by! v 1)",
            "(apply said)",
            "(->bag 1)",
            "(:size (->bag 1))",
        ] {
            assert!(CallFixture::bound_to(value).are_all_reached(), "{value}");
        }
    }

    #[test]
    fn any_other_part_may_leave_or_change_a_place_unseen() {
        for value in [
            "clock",
            "(rust \"stop()\" int)",
            "(stop 1)",
            "(said (stop 1))",
            "(+ 1 (stop 1))",
            "(apply stop)",
            "(apply alias)",
            "(add 1)",
            "(fn (x) (+ x n))",
            "(do 1)",
            "(if (< n 2) 1 2)",
            "(match n (0 1) (_ 2))",
            "(some 1)",
        ] {
            assert!(!CallFixture::bound_to(value).are_all_reached(), "{value}");
        }
    }

    #[test]
    fn only_a_function_or_a_trait_method_changes_a_place_for_sure() {
        for (value, changes) in [
            ("(more! (mut v))", true),
            ("(+ 1 (more! (mut v)))", true),
            ("(grow-by! v 1)", true),
            ("(more! (mut w))", false),
            ("(len v)", false),
            ("(pop! v)", false),
        ] {
            assert_eq!(
                CallFixture::bound_to(value).change_the_vector(),
                changes,
                "{value}"
            );
        }
    }
}
