use super::argument_effects::ArgumentEffects;
use super::call_arguments::CallArguments;
use super::enclosing_definition::EnclosingDefinition;
use super::passed_value::PassedValue;
use super::reached_calls::ReachedCalls;
use super::receiver_copies::ReceiverCopies;
use crate::core::{EarlyBoundText, ParsedTemplate, RustTemplate, TextOrigin};
use crate::ownership::loans::LoanPlace;
use crate::ownership::regions::BorrowFreeTypes;
use crate::types::{PassedCall, TypedProgram};

pub(super) struct TemplateCallOrder<'a> {
    template: &'a RustTemplate,
    call: PassedCall<'a>,
    arguments: CallArguments<'a>,
    effects: ArgumentEffects<'a>,
    borrow_free_types: BorrowFreeTypes<'a>,
    reached_calls: ReachedCalls<'a>,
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
            reached_calls: ReachedCalls::of(enclosing.program),
            program: enclosing.program,
        }
    }

    pub(super) fn bound_early(&self) -> Vec<usize> {
        let lent = self.arguments.lent_places();
        if lent.is_empty() || !self.uses_an_earlier_loan(&lent) && !self.may_overtake_an_effect() {
            return Vec::new();
        }
        self.text_on_a_lent_place(&lent)
            .map(|text| self.early_in(&text, &lent))
            .filter(|early| self.may_all_be_bound(early) && !self.take_a_lent_place(early, &lent))
            .unwrap_or_default()
    }

    fn uses_an_earlier_loan(&self, lent: &[(usize, LoanPlace)]) -> bool {
        lent.iter().any(|(lent_at, place)| {
            (lent_at + 1..self.call.arguments.len())
                .any(|later| self.arguments.runs_code(later) && self.arguments.uses(later, place))
        })
    }

    fn may_overtake_an_effect(&self) -> bool {
        self.template.template.contains(Self::ASSIGNMENT)
            && (self.arguments.evaluated()).any(|position| self.effects.may_happen_in(position))
    }

    fn text_on_a_lent_place(&self, lent: &[(usize, LoanPlace)]) -> Option<EarlyBoundText> {
        let parsed = ParsedTemplate::parse(&self.template.template)
            .expect("the expansion stage checked the template");
        EarlyBoundText::of(&parsed).filter(|text| {
            let place = text.place();
            (lent.iter()).any(|(lent_at, _)| *lent_at == place)
                && !self.rust_may_accept_a_changed_receiver(text)
        })
    }

    fn rust_may_accept_a_changed_receiver(&self, text: &EarlyBoundText) -> bool {
        matches!(text, EarlyBoundText::MethodCall { receiver, .. }
            if self.may_copy(*receiver) || !self.surely_reaches_the_call())
    }

    fn may_copy(&self, receiver: usize) -> bool {
        (self.call.lent_type(receiver))
            .is_some_and(|lent| ReceiverCopies::of(self.program).may_be_made_of(lent))
    }

    fn surely_reaches_the_call(&self) -> bool {
        (self.arguments.evaluated())
            .all(|position| (self.reached_calls).are_all_in(&self.call.arguments[position].value))
    }

    fn early_in(&self, text: &EarlyBoundText, lent: &[(usize, LoanPlace)]) -> Vec<usize> {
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
        lent: &[(usize, LoanPlace)],
    ) -> bool {
        self.arguments.runs_code(later)
            && (lent.iter())
                .filter(|(lent_at, _)| *lent_at < later)
                .any(|(lent_at, place)| {
                    if *lent_at == text.place() {
                        self.changes_the_place_of(text, later, place)
                    } else {
                        self.arguments.uses(later, place)
                    }
                })
    }

    fn changes_the_place_of(&self, text: &EarlyBoundText, later: usize, place: &LoanPlace) -> bool {
        match text {
            EarlyBoundText::MethodCall { .. } => {
                (self.reached_calls).change(&self.call.arguments[later].value, place)
            }
            EarlyBoundText::ElementAssignment { .. } => self.arguments.changes(later, place),
        }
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

    fn take_a_lent_place(&self, early: &[usize], lent: &[(usize, LoanPlace)]) -> bool {
        (lent.iter()).any(|(lent_at, _)| {
            (early.iter()).any(|position| self.effects.move_a_place_of(*position, *lent_at))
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
                "(defstruct bag :size int)\n(defstruct chest :size int :items (vec int))\n(def limit 3)\n(def start (+ limit 1))\n(type more! (fn ((mut (vec int))) int))\n(defn more! (v) (push! v 1) 1)\n(type more-of! (fn ((mut (vec int)) (mut int)) int))\n(defn more-of! (v n) (push! v 1) (set! n 2) 1)\n(type same! (fn ((mut (vec int))) (mut (vec int))))\n(defn same! (v) v)\n(type take! (fn ((mut (vec int)) chest) int))\n(defn take! (v c) (push! v 1) (:size c))\n(type sized (fn ((vec int)) int))\n(defn sized (v) (len v))\n(type run-with! (fn ((mut (vec int)) (fn (int) int)) int))\n(defn run-with! (v g) (push! v 1) (g 1))\n(type adder (fn (chest) (fn (int) int)))\n(defn adder (c) (fn (n) (+ n (:size c))))\n(def join! (rust \"{{0}}.join({{1}}, {{2}})\" (fn ((mut (vec int)) (mut (vec int)) int) unit)))\n(def raise! (rust \"{{0}}.raise({{1}}, {{2}})\" (fn ((mut int) int int) unit)))\n(def apply! (rust \"{{0}}.insert({{1}}, {{2}})\" (fn ((mut (vec int)) (fn (int) int) int) unit)))\n(def grow! (rust \"{{0}}.insert({{1}}, {{2}})\" (fn ((mut (vec int)) int int) unit)))\n(defstruct room :size int :chest chest)\n(type fill! (fn ((mut chest)) int))\n(defn fill! (c) (push! (:items c) 1) 1)\n(type raise-by-one! (fn ((mut int)) int))\n(defn raise-by-one! (n) (set! n (+ (deref n) 1)) 1)\n(def put-in! (rust \"{{0}}.put_in({{1}})\" (fn ((mut chest) int) unit)))\n(defn main ()\n  (local v (vec 1))\n  (local w (vec 1))\n  (local n 1)\n  (local b (->bag 1))\n  (local c (->chest 1 (vec 1)))\n  (local p (pair (vec 1) 2))\n  (local k (pair (vec 1) (vec 1)))\n  (local q (pair (pair (vec 1) 2) 3))\n  (local r (->room 1 (->chest 1 (vec 1))))\n  (local o (->chest 1 (vec 1)))\n  (local add (fn () (push! (:items o) 1) 1))\n  (local copied (fn (x) (+ x n)))\n  (local moved (adder (->chest 1 (vec 1))))\n  (local grown {call})\n  (println (len w) n))"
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
    fn an_argument_runs_early_only_if_it_changes_a_place_that_overlaps_the_receiver() {
        for (lent, changing, bound) in [
            ("(:items c)", "(more! (mut (:items c)))", vec![2]),
            ("(:items c)", "(fill! (mut c))", vec![2]),
            ("(:items (:chest r))", "(fill! (mut (:chest r)))", vec![2]),
            ("(:items c)", "(raise-by-one! (mut (:size c)))", vec![]),
            (
                "(:items (:chest r))",
                "(raise-by-one! (mut (:size (:chest r))))",
                vec![],
            ),
            (
                "(:items (:chest r))",
                "(raise-by-one! (mut (:size r)))",
                vec![],
            ),
            ("(:items c)", "(fill! (mut o))", vec![]),
            ("(:items o)", "(add)", vec![]),
        ] {
            let call = format!("(grow! (mut {lent}) 0 {changing})");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert_eq!(early, bound, "{call}");
        }
    }

    #[test]
    fn an_argument_that_changes_a_part_of_the_receiver_runs_early() {
        let call = "(put-in! (mut c) (raise-by-one! (mut (:size c))))";
        assert_eq!(OrderFixture::bound_early(call, "{0}.put_in({1})"), [1]);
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
            ("(more! (mut w))", vec![1, 2]),
            ("limit", vec![2]),
            ("(:size b)", vec![2]),
        ] {
            let call = format!("(grow! (mut v) {value} (more! (mut v)))");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert_eq!(early, bound, "{value}");
        }
    }

    #[test]
    fn an_argument_runs_before_a_later_one_that_moves_a_place_it_uses() {
        for call in [
            "(grow! (mut v) (:size c) (take! (mut v) c))",
            "(grow! (mut v) (+ (:size c) 1) (+ (take! (mut v) c) 1))",
        ] {
            let early = OrderFixture::bound_early(call, OrderFixture::INSERT);
            assert_eq!(early, [1, 2], "{call}");
        }
    }

    #[test]
    fn an_index_runs_before_an_assigned_value_that_moves_its_place_at_any_depth() {
        for (index, moving) in [
            ("(:size c)", "(do (local d c) (:size d))"),
            ("(:size c)", "(if (< n 2) (take! (mut w) c) 3)"),
            (
                "(:size c)",
                "(match (some c) ((some d) (take! (mut w) d)) (none 0))",
            ),
            ("(:size c)", "((fn () (take! (mut w) c)))"),
            (
                "(second (first q))",
                "(do (local part (first q)) (second part))",
            ),
        ] {
            let call = format!("(grow! (mut v) {index} {moving})");
            let early = OrderFixture::bound_early(&call, OrderFixture::PUT);
            assert_eq!(early, [1], "{call}");
        }
    }

    #[test]
    fn an_index_stays_in_the_text_if_the_assigned_value_leaves_its_place() {
        for (index, reading) in [
            ("n", "(do (local m n) m)"),
            ("(:size c)", "(do (len (:items c)))"),
            ("(second p)", "(do (local part (first p)) (len part))"),
        ] {
            let call = format!("(grow! (mut v) {index} {reading})");
            let early = OrderFixture::bound_early(&call, OrderFixture::PUT);
            assert!(early.is_empty(), "{call}");
        }
    }

    #[test]
    fn a_method_call_that_rust_may_accept_binds_none_early() {
        for arguments in [
            "0 (do (set! v (vec 2)) 1)",
            "0 (if (< n 2) (more! (mut v)) 1)",
            "0 (+ (more! (mut v)) (rust \"stop()\" int))",
            "0 (unwrap (pop! v))",
            "(rust \"stop()\" int) (more! (mut v))",
            "(do (set! v (vec 2)) 1) (more! (mut v))",
            "(more! (mut v)) (rust \"stop()\" int)",
        ] {
            let call = format!("(grow! (mut v) {arguments})");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert!(early.is_empty(), "{call}");
        }
    }

    #[test]
    fn an_argument_stays_in_the_text_if_a_later_one_leaves_its_place() {
        for (value, reading) in [
            ("n", "(+ (more! (mut v)) n)"),
            ("(:size c)", "(+ (more! (mut v)) (:size c))"),
            ("(:size c)", "(+ (more! (mut v)) (len (:items c)))"),
            ("(second p)", "(+ (more! (mut v)) (sized (first p)))"),
            ("(:size r)", "(more-of! (mut v) (mut (:size (:chest r))))"),
        ] {
            let call = format!("(grow! (mut v) {value} {reading})");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert_eq!(early, [2], "{call}");
        }
    }

    #[test]
    fn a_call_binds_none_early_if_one_moves_the_place_of_the_mut_argument() {
        for (lent, moving) in [("v", "(sized v)"), ("(:items c)", "(take! (mut w) c)")] {
            let call = format!("(grow! (mut {lent}) 0 {moving})");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert!(early.is_empty(), "{call}");
        }
    }

    #[test]
    fn an_argument_runs_before_an_assigned_value_if_either_moves_a_place_of_both() {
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
            let call = format!("(apply! (mut v) {closure} (run-with! (mut v) {closure}))");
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
    fn a_template_of_the_compiler_binds_early_only_for_a_shared_place() {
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
    fn a_later_argument_that_reads_beside_a_lent_field_stays_in_the_text() {
        for (reader, bound) in [("(len (:items c))", vec![2]), ("(+ (:size c) 1)", vec![])] {
            let call = format!("(join! (mut v) (mut (:items c)) {reader})");
            let early = OrderFixture::bound_early(&call, "{0}.join({1}, {2})");
            assert_eq!(early, bound, "{reader}");
        }
    }

    #[test]
    fn a_call_binds_early_if_one_moves_a_place_beside_the_mut_argument() {
        for (moved, bound) in [("(second k)", vec![2]), ("(first k)", vec![])] {
            let changing = format!("(+ (more! (mut (first k))) (sized {moved}))");
            let call = format!("(grow! (mut (first k)) 0 {changing})");
            let early = OrderFixture::bound_early(&call, OrderFixture::INSERT);
            assert_eq!(early, bound, "{moved}");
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
