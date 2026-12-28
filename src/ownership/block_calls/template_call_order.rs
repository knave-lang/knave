use super::argument_effects::ArgumentEffects;
use super::call_arguments::CallArguments;
use super::enclosing_definition::EnclosingDefinition;
use super::passed_value::PassedValue;
use super::receiver_copies::ReceiverCopies;
use crate::core::{BindingId, EarlyBoundText, ParsedTemplate, RustTemplate, TextOrigin};
use crate::ownership::regions::BorrowFreeTypes;
use crate::types::{PassedCall, TypedProgram};

pub(super) struct TemplateCallOrder<'a> {
    template: &'a RustTemplate,
    call: PassedCall<'a>,
    arguments: CallArguments<'a>,
    effects: ArgumentEffects<'a>,
    borrow_free_types: BorrowFreeTypes<'a>,
    program: &'a TypedProgram,
}

impl<'a> TemplateCallOrder<'a> {
    const ASSIGNMENT: char = '=';

    pub(super) fn of(
        enclosing: EnclosingDefinition<'a>,
        template: &'a RustTemplate,
        call: PassedCall<'a>,
    ) -> Self {
        Self {
            template,
            call,
            arguments: CallArguments::of(call),
            effects: ArgumentEffects::of(enclosing, call),
            borrow_free_types: BorrowFreeTypes::of(enclosing.program),
            program: enclosing.program,
        }
    }

    pub(super) fn bound_early(&self) -> Vec<usize> {
        let lent = self.arguments.lent_roots();
        if lent.is_empty() || !self.uses_an_earlier_loan(&lent) && !self.may_overtake_an_effect() {
            return Vec::new();
        }
        self.text_on_a_lent_place(&lent)
            .map(|text| self.early_in(&text, &lent))
            .filter(|early| self.may_all_be_bound(early) && !self.take_a_lent_local(early, &lent))
            .unwrap_or_default()
    }

    fn uses_an_earlier_loan(&self, lent: &[(usize, BindingId)]) -> bool {
        lent.iter().any(|&(lent_at, root)| {
            (lent_at + 1..self.call.arguments.len()).any(|later| {
                self.arguments.runs_code(later) && self.arguments.mentions(later, root)
            })
        })
    }

    fn may_overtake_an_effect(&self) -> bool {
        self.template.template.contains(Self::ASSIGNMENT)
            && (self.arguments.evaluated()).any(|position| self.effects.may_happen_in(position))
    }

    fn text_on_a_lent_place(&self, lent: &[(usize, BindingId)]) -> Option<EarlyBoundText> {
        let parsed = ParsedTemplate::parse(&self.template.template)
            .expect("the expansion stage checked the template");
        EarlyBoundText::of(&parsed).filter(|text| {
            let place = text.place();
            (lent.iter()).any(|(lent_at, _)| *lent_at == place) && !self.may_copy_its_receiver(text)
        })
    }

    fn may_copy_its_receiver(&self, text: &EarlyBoundText) -> bool {
        matches!(text, EarlyBoundText::MethodCall { receiver, .. }
            if (self.call.lent_type(*receiver))
                .is_some_and(|lent| ReceiverCopies::of(self.program).may_be_made_of(lent)))
    }

    fn early_in(&self, text: &EarlyBoundText, lent: &[(usize, BindingId)]) -> Vec<usize> {
        let mut early = Vec::new();
        for &position in text.movable().iter().rev() {
            if self.arguments.is_evaluated(position)
                && (self.meets_an_earlier_loan(text, position, lent)
                    || self.is_overtaken(text, position)
                    || self.passes_an_effect_of(position, &early))
            {
                early.push(position);
            }
        }
        early.reverse();
        early
    }

    fn meets_an_earlier_loan(
        &self,
        text: &EarlyBoundText,
        later: usize,
        lent: &[(usize, BindingId)],
    ) -> bool {
        self.arguments.runs_code(later)
            && (lent.iter())
                .filter(|(lent_at, _)| *lent_at < later)
                .any(|&(lent_at, root)| {
                    if lent_at == text.place() {
                        self.arguments.changes(later, root)
                    } else {
                        self.arguments.mentions(later, root)
                    }
                })
    }

    fn is_overtaken(&self, text: &EarlyBoundText, earlier: usize) -> bool {
        (earlier + 1..self.call.arguments.len())
            .any(|later| text.overtakes(earlier, later) && self.keeps_the_order_of(earlier, later))
    }

    fn keeps_the_order_of(&self, earlier: usize, later: usize) -> bool {
        match self.template.origin {
            TextOrigin::Written => self.effects.show_the_order_of(earlier, later),
            _ => self.effects.interfere(earlier, later),
        }
    }

    fn passes_an_effect_of(&self, earlier: usize, early: &[usize]) -> bool {
        (early.iter()).any(|later| self.effects.show_the_order_of(earlier, *later))
    }

    fn may_all_be_bound(&self, early: &[usize]) -> bool {
        (early.iter()).all(|position| {
            (PassedValue::of(&self.call.arguments[*position]).ty())
                .is_some_and(|ty| self.borrow_free_types.admit(ty))
        })
    }

    fn take_a_lent_local(&self, early: &[usize], lent: &[(usize, BindingId)]) -> bool {
        (lent.iter()).any(|(lent_at, _)| {
            (early.iter()).any(|position| self.effects.move_a_local_of(*position, *lent_at))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{EnclosingDefinition, TemplateCallOrder};
    use crate::core::{RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::PassedCall;

    struct OrderFixture;

    impl OrderFixture {
        const INSERT: &'static str = "{0}.insert({1}, {2})";
        const PUT: &'static str = "{0}[{index 1}] = {2}";
        const READ_LATER: &'static str = "(grow! (mut v) 0 (len v))";
        const CHANGED_LATER: &'static str = "(grow! (mut v) (len w) (more! (mut v)))";
        const CHANGED_BY_ITS_LAST_ARGUMENT: &'static str = "(grow! (mut v) 0 (more! (mut v)))";
        const EFFECTS_IN_BOTH: &'static str = "(grow! (mut v) (more! (mut w)) (+ n 1))";
        const CHANGED_BESIDE_ITS_VALUE: &'static str =
            "(grow! (mut v) n (more-of! (mut v) (mut n)))";
        const CHANGED_BESIDE_ANOTHER_VALUE: &'static str = "(grow! (mut v) n (more! (mut v)))";

        fn bound_early(call: &str, template: &str) -> Vec<usize> {
            Self::bound_early_from(TextOrigin::Written, call, template)
        }

        fn bound_early_from(origin: TextOrigin, call: &str, template: &str) -> Vec<usize> {
            let source = LambdaSource::new(&format!(
                "(defstruct bag :size int)\n(defstruct chest :size int :items (vec int))\n(def limit 3)\n(def start (+ limit 1))\n(type more! (fn ((mut (vec int))) int))\n(defn more! (v) (push! v 1) 1)\n(type more-of! (fn ((mut (vec int)) (mut int)) int))\n(defn more-of! (v n) (push! v 1) (set! n 2) 1)\n(type same! (fn ((mut (vec int))) (mut (vec int))))\n(defn same! (v) v)\n(type take! (fn ((mut (vec int)) chest) int))\n(defn take! (v c) (push! v 1) (:size c))\n(type sized (fn ((vec int)) int))\n(defn sized (v) (len v))\n(type adder (fn (chest) (fn (int) int)))\n(defn adder (c) (fn (n) (+ n (:size c))))\n(def join! (rust \"{{0}}.join({{1}}, {{2}})\" (fn ((mut (vec int)) (mut (vec int)) int) unit)))\n(def raise! (rust \"{{0}}.raise({{1}}, {{2}})\" (fn ((mut int) int int) unit)))\n(def apply! (rust \"{{0}}.insert({{1}}, {{2}})\" (fn ((mut (vec int)) (fn (int) int) int) unit)))\n(def grow! (rust \"{{0}}.insert({{1}}, {{2}})\" (fn ((mut (vec int)) int int) unit)))\n(defn main ()\n  (local v (vec 1))\n  (local w (vec 1))\n  (local n 1)\n  (local b (->bag 1))\n  (local c (->chest 1 (vec 1)))\n  (local p (pair (vec 1) 2))\n  (local copied (fn (x) (+ x n)))\n  (local moved (adder (->chest 1 (vec 1))))\n  (local grown {call})\n  (println (len w) n))"
            ));
            let grown = source.bound("grown");
            let call = PassedCall::of(grown).expect("the value is a call");
            let hole = TypeExpr::new(TypeExprKind::Hole, grown.span);
            let template = RustTemplate::without_clauses(template, hole, origin);
            let enclosing = EnclosingDefinition {
                program: source.program(),
                value: Some(source.definition("main")),
            };
            TemplateCallOrder::of(enclosing, &template, call).bound_early()
        }
    }

    #[test]
    fn a_mut_receiver_lets_a_later_argument_read_its_place() {
        let early = OrderFixture::bound_early(OrderFixture::READ_LATER, OrderFixture::INSERT);
        assert!(early.is_empty());
    }

    #[test]
    fn an_argument_that_changes_the_mut_receiver_runs_early_with_the_code_before_it() {
        let early = OrderFixture::bound_early(OrderFixture::CHANGED_LATER, OrderFixture::INSERT);
        assert_eq!(early, [1, 2]);
    }

    #[test]
    fn a_place_runs_early_only_if_a_later_argument_changes_it() {
        let template = OrderFixture::INSERT;
        let changed = OrderFixture::bound_early(OrderFixture::CHANGED_BESIDE_ITS_VALUE, template);
        let kept = OrderFixture::bound_early(OrderFixture::CHANGED_BESIDE_ANOTHER_VALUE, template);
        assert_eq!(changed, [1, 2]);
        assert_eq!(kept, [2]);
    }

    #[test]
    fn a_value_with_an_effect_runs_before_a_later_argument_that_runs_early() {
        for (value, bound) in [
            ("start", vec![1, 2]),
            ("(rust \"tick()\" int)", vec![1, 2]),
            ("limit", vec![2]),
            ("(:size b)", vec![2]),
            ("(if (< n 2) n 3)", vec![2]),
        ] {
            let call = format!("(grow! (mut v) {value} (more! (mut v)))");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert_eq!(early, bound, "{value}");
        }
    }

    #[test]
    fn an_argument_runs_before_a_later_one_that_moves_a_local_it_uses() {
        for (value, moving) in [
            ("(:size c)", "(take! (mut v) c)"),
            ("(if (< (:size c) 2) n 3)", "(take! (mut v) c)"),
            ("(:size c)", "(do (local d c) (push! v 1) (:size d))"),
            ("(:size c)", "(if (< n 2) (take! (mut v) c) 3)"),
            (
                "(:size c)",
                "(match (some c) ((some d) (take! (mut v) d)) (none 0))",
            ),
            ("(:size c)", "((fn () (take! (mut v) c)))"),
            (
                "(second p)",
                "(do (local part (first p)) (push! v 1) (len part))",
            ),
        ] {
            let call = format!("(grow! (mut v) {value} {moving})");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert_eq!(early, [1, 2], "{call}");
        }
    }

    #[test]
    fn an_argument_stays_in_the_text_if_a_later_one_copies_or_reads_its_local() {
        for (value, reading) in [
            ("n", "(do (local m n) (push! v 1) m)"),
            ("(:size c)", "(do (push! v 1) (:size c))"),
            ("(:size c)", "(do (push! v 1) (len (:items c)))"),
            ("(:size c)", "(take! (mut v) (->chest 1 (vec 1)))"),
        ] {
            let call = format!("(grow! (mut v) {value} {reading})");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert_eq!(early, [2], "{call}");
        }
    }

    #[test]
    fn a_call_binds_none_early_if_one_moves_the_local_of_the_mut_argument() {
        for (lent, moving) in [("v", "(sized v)"), ("(:items c)", "(take! (mut w) c)")] {
            let call = format!("(grow! (mut {lent}) 0 {moving})");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert!(early.is_empty(), "{call}");
        }
    }

    #[test]
    fn an_argument_runs_before_an_assigned_value_if_either_moves_a_local_of_both() {
        for origin in [TextOrigin::Written, TextOrigin::Embedded] {
            for call in [
                "(grow! (mut v) (:size c) (take! (mut w) c))",
                "(grow! (mut v) (take! (mut w) c) (:size c))",
            ] {
                let early = OrderFixture::bound_early_from(origin, call, OrderFixture::PUT);
                assert_eq!(early, [1], "{call}");
            }
        }
    }

    #[test]
    fn an_argument_that_meets_the_changes_of_an_assigned_value_runs_before_it() {
        for call in [
            "(grow! (mut v) (more! (mut w)) (len w))",
            "(grow! (mut v) (len w) (more! (mut w)))",
            "(grow! (mut v) n (more-of! (mut w) (mut n)))",
        ] {
            let early = OrderFixture::bound_early(call, OrderFixture::PUT);
            assert_eq!(early, [1], "{call}");
        }
    }

    #[test]
    fn an_argument_with_an_effect_runs_before_an_assigned_value_with_one() {
        let template = OrderFixture::PUT;
        for (call, bound) in [
            (OrderFixture::EFFECTS_IN_BOTH, vec![1]),
            ("(grow! (mut v) start (rust \"tick()\" int))", vec![1]),
            ("(grow! (mut v) limit start)", vec![]),
            ("(grow! (mut v) (more! (mut w)) 7)", vec![]),
            ("(grow! (mut v) n (more! (mut w)))", vec![]),
        ] {
            assert_eq!(OrderFixture::bound_early(call, template), bound, "{call}");
        }
    }

    #[test]
    fn a_call_binds_none_early_if_a_closure_must_run_first() {
        for (closure, bound) in [("copied", vec![2]), ("moved", vec![])] {
            let call =
                format!("(apply! (mut v) {closure} (do (local g {closure}) (push! v 1) (g 1)))");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert_eq!(early, bound, "{call}");
        }
    }

    #[test]
    fn a_closure_that_rust_copies_is_not_moved() {
        for (closure, bound) in [("copied", vec![]), ("moved", vec![1])] {
            let call = format!("(grow! (mut v) ({closure} 1) (do (local g {closure}) (g 1)))");
            let early =
                OrderFixture::bound_early_from(TextOrigin::Embedded, &call, OrderFixture::PUT);
            assert_eq!(early, bound, "{call}");
        }
    }

    #[test]
    fn a_template_of_the_compiler_binds_early_only_for_a_shared_local() {
        let template = OrderFixture::PUT;
        for (call, bound) in [
            (OrderFixture::EFFECTS_IN_BOTH, vec![]),
            ("(grow! (mut v) (more! (mut w)) (len w))", vec![1]),
            ("(grow! (same! (mut v)) (more! (mut w)) (len w))", vec![]),
        ] {
            let early = OrderFixture::bound_early_from(TextOrigin::Embedded, call, template);
            assert_eq!(early, bound, "{call}");
        }
    }

    #[test]
    fn an_index_that_changes_the_indexed_place_runs_before_an_assignment() {
        let early =
            OrderFixture::bound_early("(grow! (mut v) (more! (mut v)) 7)", OrderFixture::PUT);
        assert_eq!(early, [1]);
    }

    #[test]
    fn an_assigned_value_that_changes_its_place_stays_in_the_text() {
        let early = OrderFixture::bound_early(
            OrderFixture::CHANGED_BY_ITS_LAST_ARGUMENT,
            OrderFixture::PUT,
        );
        assert!(early.is_empty());
    }

    #[test]
    fn a_later_argument_that_reads_a_place_lent_beside_the_receiver_runs_early() {
        for (reader, bound) in [("(len w)", vec![2]), ("(len v)", vec![]), ("n", vec![])] {
            let call = format!("(join! (mut v) (mut w) {reader})");
            let early = OrderFixture::bound_early(&call, "{0}.join({1}, {2})");
            assert_eq!(early, bound, "{reader}");
        }
    }

    #[test]
    fn a_method_whose_receiver_rust_copies_binds_none_early() {
        for (template, bound) in [("{0}.pow({1})", vec![]), ("{0}[{index 1}] = {2}", vec![1])] {
            let call = "(raise! (mut n) (do (set! n 2) 1) 1)";
            assert_eq!(
                OrderFixture::bound_early(call, template),
                bound,
                "{template}"
            );
        }
    }

    #[test]
    fn a_method_on_a_place_that_the_call_does_not_lend_binds_none_early() {
        let call = "(grow! (same! (mut v)) (more! (mut w)) (len w))";
        for template in [OrderFixture::INSERT, OrderFixture::PUT] {
            assert!(
                OrderFixture::bound_early(call, template).is_empty(),
                "{template}"
            );
        }
    }

    #[test]
    fn every_other_text_keeps_its_arguments() {
        for template in [
            "{0}[{1}] = {2}",
            "{0}[{index 1}] += {2}",
            "{0}.len() as i64 + {1} + {2}",
            "Vec::insert({0}, {1}, {2})",
            "{{ {0}.insert({1}, {2}) }}",
            "{0}.insert({1} as usize, {2})",
        ] {
            for call in [OrderFixture::CHANGED_LATER, OrderFixture::EFFECTS_IN_BOTH] {
                let early = OrderFixture::bound_early(call, template);
                assert!(early.is_empty(), "{template}: {call}");
            }
        }
    }
}
