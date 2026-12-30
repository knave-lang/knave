use crate::core::{BindingId, TextOrigin};
use crate::ownership::block_calls::trait_method_callee::TraitMethodCallee;
use crate::ownership::loans::LoanPlace;
use crate::ownership::subtree::Subtree;
use crate::types::{ProgramDefinitions, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub struct CertainUses<'p> {
    program: &'p TypedProgram,
}

impl<'p> CertainUses<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn overlap(self, value: &TypedExpr, lent: &LoanPlace) -> bool {
        Subtree::reached(value, |part| self.parts_used_for_sure(part))
            .into_iter()
            .filter_map(LoanPlace::of)
            .any(|used| used.overlaps(lent))
    }

    fn parts_used_for_sure(self, expr: &TypedExpr) -> Vec<&TypedExpr> {
        match &expr.kind {
            TypedExprKind::Call(callee, arguments) if self.uses_each_argument(callee) => {
                arguments.iter().map(|argument| &argument.value).collect()
            }
            TypedExprKind::Borrow(_, value) | TypedExprKind::Deref(value) => vec![value],
            _ => Vec::new(),
        }
    }

    fn uses_each_argument(self, callee: &TypedExpr) -> bool {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => true,
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                TraitMethodCallee::method(self.program, callee).is_some()
                    || self.defines_a_function_or_a_prelude_template(binding)
            }
            _ => false,
        }
    }

    fn defines_a_function_or_a_prelude_template(self, binding: BindingId) -> bool {
        ProgramDefinitions::new(self.program)
            .find(binding)
            .is_some_and(|definition| match &definition.value.kind {
                TypedExprKind::Fn(_) => true,
                TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                    template.origin == TextOrigin::Embedded
                }
                _ => false,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::CertainUses;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::LoanPlace;

    struct LentPart;

    impl LentPart {
        const DEFINITIONS: &'static str = "(defstruct duo :a (vec int) :b (vec int))\n(defstruct outer :left duo :right duo)\n(deftrait sized (size-of (fn ((ref self)) int)))\n(impl sized duo (size-of (d) (len (:a d))))\n(type total (fn ((ref duo)) int))\n(defn total (d) (len (:a d)))\n(def alias total)\n(def quit (rust \"quit({0})\" (fn (int) int)))";

        fn is_used_for_sure_in(lent: &str, value: &str) -> bool {
            let source = LambdaSource::new(&format!(
                "{}\n(type read (fn ((mut duo)) int))\n(defn read (r)\n  (local d (->duo (vec 1) (vec 1)))\n  (local o (->outer (->duo (vec 1) (vec 1)) (->duo (vec 1) (vec 1))))\n  (local n 1)\n  (local add (fn (x) (+ x 1)))\n  (local place {lent})\n  (local value {value})\n  value)\n(defn main ()\n  (local d (->duo (vec 1) (vec 1)))\n  (println (read (mut d))))",
                Self::DEFINITIONS,
            ));
            let lent = source.bound("place").children();
            let place = LoanPlace::of(lent.first().expect("a borrow")).expect("a place");
            CertainUses::of(source.program()).overlap(source.bound("value"), &place)
        }
    }

    #[test]
    fn a_use_overlaps_the_same_place_a_part_of_it_and_a_whole_that_holds_it() {
        for (lent, value) in [
            ("(ref (:a d))", "(len (:a d))"),
            ("(ref (:a d))", "(total d)"),
            ("(ref d)", "(len (:a d))"),
            ("(ref (:left o))", "(len (:a (:left o)))"),
            ("(ref (:a (:left o)))", "(total (:left o))"),
            ("(ref (:a r))", "(total r)"),
            ("(ref n)", "(+ 1 (deref (ref n)))"),
        ] {
            assert!(LentPart::is_used_for_sure_in(lent, value), "{lent} {value}");
        }
    }

    #[test]
    fn a_use_of_another_field_or_another_local_overlaps_nothing() {
        for (lent, value) in [
            ("(ref (:a d))", "(len (:b d))"),
            ("(ref (:a d))", "(total (:left o))"),
            ("(ref (:a (:left o)))", "(len (:b (:left o)))"),
            ("(ref (:a (:left o)))", "(total (:right o))"),
            ("(ref (:a r))", "(+ n (len (:b r)))"),
        ] {
            assert!(
                !LentPart::is_used_for_sure_in(lent, value),
                "{lent} {value}"
            );
        }
    }

    #[test]
    fn a_call_uses_each_of_its_arguments() {
        for value in [
            "(+ 1 (len (:a d)))",
            "(add (len (:a d)))",
            "(size-of d)",
            "(total (ref d))",
        ] {
            assert!(
                LentPart::is_used_for_sure_in("(ref (:a d))", value),
                "{value}"
            );
        }
    }

    #[test]
    fn rust_may_accept_a_use_in_any_other_form() {
        for value in [
            "(quit (len (:a d)))",
            "(alias d)",
            "((fn (_) 3) (total d))",
            "(if (> n 0) (len (:a d)) 1)",
            "(do (local _ d) 3)",
            "(len (:b (assoc d :a (vec 3))))",
        ] {
            assert!(
                !LentPart::is_used_for_sure_in("(ref (:a d))", value),
                "{value}"
            );
        }
    }
}
