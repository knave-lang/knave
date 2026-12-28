use super::argument_effects::ArgumentEffects;
use super::call_arguments::CallArguments;
use super::enclosing_definition::EnclosingDefinition;
use super::passed_value::PassedValue;
use super::template_text::TemplateText;
use crate::core::{
    BindingId, EvaluationOrder, ParsedTemplate, PassedOnArguments, PlaceholderOrder, RustTemplate,
    TextOrigin,
};
use crate::ownership::regions::BorrowFreeTypes;
use crate::types::{OwnedPlace, PassedCall};

pub(super) struct TemplateCallOrder<'a> {
    template: &'a RustTemplate,
    call: PassedCall<'a>,
    arguments: CallArguments<'a>,
    effects: ArgumentEffects<'a>,
    borrow_free_types: BorrowFreeTypes<'a>,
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
        }
    }

    pub(super) fn bound_early(&self) -> Vec<usize> {
        let lent = self.arguments.lent_roots();
        if self.stays_whole(&lent) {
            return Vec::new();
        }
        let parsed = ParsedTemplate::parse(&self.template.template)
            .expect("the expansion stage checked the template");
        let in_conflict = self.in_conflict(&TemplateText::new(parsed.pieces()), &lent);
        let ordered = self.ordered_around_an_assignment();
        if (in_conflict.is_empty() && ordered.is_empty()) || self.saves_each_argument(&parsed) {
            return Vec::new();
        }
        let early = self.early_for(&in_conflict, &ordered, &EvaluationOrder::of(&parsed));
        if self.may_all_be_bound(&early, &parsed) && !self.take_a_lent_local(&early, &lent) {
            early
        } else {
            Vec::new()
        }
    }

    fn may_all_be_bound(&self, early: &[usize], template: &ParsedTemplate) -> bool {
        let passed_on = PassedOnArguments::of(template);
        (early.iter()).all(|position| {
            passed_on.contain(*position)
                && (PassedValue::of(&self.call.arguments[*position]).ty())
                    .is_some_and(|ty| self.borrow_free_types.admit(ty))
        })
    }

    fn take_a_lent_local(&self, early: &[usize], lent: &[(usize, BindingId)]) -> bool {
        (lent.iter()).any(|(lent_at, _)| {
            (early.iter()).any(|position| self.effects.move_a_local_of(*position, *lent_at))
        })
    }

    fn stays_whole(&self, lent: &[(usize, BindingId)]) -> bool {
        (lent.is_empty() && !self.is_written())
            || !(self.uses_an_earlier_loan(lent) || self.assigns() && self.has_an_effect())
    }

    fn has_an_effect(&self) -> bool {
        (self.arguments.evaluated()).any(|position| self.effects.may_happen_in(position))
    }

    fn uses_an_earlier_loan(&self, lent: &[(usize, BindingId)]) -> bool {
        lent.iter().any(|&(lent_at, root)| {
            (lent_at + 1..self.call.arguments.len()).any(|later| {
                self.arguments.runs_code(later) && self.arguments.mentions(later, root)
            })
        })
    }

    fn assigns(&self) -> bool {
        self.template.template.contains(Self::ASSIGNMENT)
    }

    fn is_written(&self) -> bool {
        self.template.origin == TextOrigin::Written
    }

    fn saves_each_argument(&self, template: &ParsedTemplate) -> bool {
        let arguments = self.call.arguments.iter().enumerate();
        let places: Vec<bool> = arguments
            .map(|(position, argument)| {
                OwnedPlace::is_dereferenced_by(template, position, argument)
            })
            .collect();
        PlaceholderOrder::of(template).binds_arguments(&places)
    }

    fn in_conflict(&self, text: &TemplateText, lent: &[(usize, BindingId)]) -> Vec<(usize, usize)> {
        let count = self.call.arguments.len();
        (lent.iter())
            .flat_map(|&(lent_at, root)| {
                (lent_at + 1..count)
                    .filter(move |later| {
                        self.arguments.runs_code(*later)
                            && self.conflicts(text, (lent_at, root), *later)
                    })
                    .map(move |later| (lent_at, later))
            })
            .collect()
    }

    fn conflicts(
        &self,
        text: &TemplateText,
        (lent_at, root): (usize, BindingId),
        later: usize,
    ) -> bool {
        if text.autorefs_argument(lent_at) {
            self.arguments.changes(later, root)
        } else {
            self.arguments.mentions(later, root)
        }
    }

    fn ordered_around_an_assignment(&self) -> Vec<(usize, usize)> {
        if !self.assigns() {
            return Vec::new();
        }
        let count = self.call.arguments.len();
        self.arguments
            .evaluated()
            .flat_map(|earlier| (earlier + 1..count).map(move |later| (earlier, later)))
            .filter(|&(earlier, later)| self.keeps_the_order_of(earlier, later))
            .collect()
    }

    fn keeps_the_order_of(&self, earlier: usize, later: usize) -> bool {
        if self.is_written() {
            self.effects.show_the_order_of(earlier, later)
        } else {
            self.effects.interfere(earlier, later)
        }
    }

    fn early_for(
        &self,
        in_conflict: &[(usize, usize)],
        ordered: &[(usize, usize)],
        order: &EvaluationOrder,
    ) -> Vec<usize> {
        let overtaken = (ordered.iter())
            .filter(|(earlier, later)| order.overtakes(*earlier, *later))
            .map(|(earlier, _)| *earlier);
        let changing = (in_conflict.iter())
            .filter(|(lent, later)| !order.assigns_before_any_use(*lent, *later))
            .map(|(_, later)| *later);
        let first: Vec<usize> = overtaken.chain(changing).collect();
        self.joined_by_effects(&first, &self.movable(order))
    }

    fn joined_by_effects(&self, first: &[usize], movable: &[usize]) -> Vec<usize> {
        let mut early = Vec::new();
        for &position in movable.iter().rev() {
            if first.contains(&position) || self.passes_an_effect_of(position, &early) {
                early.push(position);
            }
        }
        early.reverse();
        early
    }

    fn passes_an_effect_of(&self, earlier: usize, early: &[usize]) -> bool {
        (early.iter()).any(|later| self.effects.show_the_order_of(earlier, *later))
    }

    fn movable(&self, order: &EvaluationOrder) -> Vec<usize> {
        let mut staying = Vec::new();
        let mut movable = Vec::new();
        let named = (self.arguments.evaluated()).filter(|position| order.names(*position));
        for position in named {
            if order.runs_once(position) && !self.passes_one_of(&staying, position) {
                movable.push(position);
            } else {
                staying.push(position);
            }
        }
        movable
    }

    fn passes_one_of(&self, staying: &[usize], position: usize) -> bool {
        (staying.iter()).any(|earlier| self.effects.show_the_order_of(*earlier, position))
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
        const READ_LATER: &'static str = "(grow! (mut v) 0 (len v))";
        const READ_EARLIER: &'static str = "(grow! (mut w) (len v) (more! (mut v)))";
        const CHANGED_LATER: &'static str = "(grow! (mut v) (len w) (more! (mut v)))";
        const CHANGED_BY_ITS_LAST_ARGUMENT: &'static str = "(grow! (mut v) 0 (more! (mut v)))";
        const EFFECTS_IN_BOTH: &'static str = "(grow! (mut v) (more! (mut w)) (+ n 1))";
        const CHANGED_BESIDE_ITS_VALUE: &'static str =
            "(grow! (mut v) n (more-of! (mut v) (mut n)))";
        const CHANGED_BESIDE_ANOTHER_VALUE: &'static str = "(grow! (mut v) n (more! (mut v)))";
        const REBORROW_READ_LATER: &'static str = "(grow! r 0 (len r))";

        fn bound_early(call: &str, template: &str) -> Vec<usize> {
            Self::bound_early_from(TextOrigin::Written, call, template)
        }

        fn bound_early_from(origin: TextOrigin, call: &str, template: &str) -> Vec<usize> {
            let source = LambdaSource::new(&format!(
                "(defstruct bag :size int)\n(defstruct chest :size int :items (vec int))\n(def limit 3)\n(def start (+ limit 1))\n(type more! (fn ((mut (vec int))) int))\n(defn more! (v) (push! v 1) 1)\n(type more-of! (fn ((mut (vec int)) (mut int)) int))\n(defn more-of! (v n) (push! v 1) (set! n 2) 1)\n(type same! (fn ((mut (vec int))) (mut (vec int))))\n(defn same! (v) v)\n(type take! (fn ((mut (vec int)) chest) int))\n(defn take! (v c) (push! v 1) (:size c))\n(type sized (fn ((vec int)) int))\n(defn sized (v) (len v))\n(type adder (fn (chest) (fn (int) int)))\n(defn adder (c) (fn (n) (+ n (:size c))))\n(def apply! (rust \"{{0}}.insert({{1}}(1), {{2}})\" (fn ((mut (vec int)) (fn (int) int) int) unit)))\n(def grow! (rust \"{{0}}.insert({{1}}, {{2}})\" (fn ((mut (vec int)) int int) unit)))\n(defn main ()\n  (local v (vec 1))\n  (local w (vec 1))\n  (local n 1)\n  (local b (->bag 1))\n  (local c (->chest 1 (vec 1)))\n  (local p (pair (vec 1) 2))\n  (local copied (fn (x) (+ x n)))\n  (local moved (adder (->chest 1 (vec 1))))\n  (local r (mut v))\n  (local grown {call})\n  (println (len w) n))"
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
        let early = OrderFixture::bound_early(OrderFixture::READ_LATER, "{0}.insert({1}, {2})");
        assert!(early.is_empty());
    }

    #[test]
    fn an_argument_that_changes_the_mut_receiver_runs_early_with_the_code_before_it() {
        let early = OrderFixture::bound_early(OrderFixture::CHANGED_LATER, "{0}.insert({1}, {2})");
        assert_eq!(early, [1, 2]);
    }

    #[test]
    fn a_place_runs_early_only_if_a_later_argument_changes_it() {
        let template = "{0}.insert({1}, {2})";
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
            let early = OrderFixture::bound_early(&call, "{0}.insert({1}, {2})");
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
            let early = OrderFixture::bound_early(&call, "{0}.insert({1}, {2})");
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
            let early = OrderFixture::bound_early(&call, "{0}.insert({1}, {2})");
            assert_eq!(early, [2], "{call}");
        }
    }

    #[test]
    fn a_call_binds_none_early_if_one_moves_the_local_of_the_mut_argument() {
        for (lent, moving) in [("v", "(sized v)"), ("(:items c)", "(take! (mut w) c)")] {
            let call = format!("(grow! (mut {lent}) 0 {moving})");
            let early = OrderFixture::bound_early(&call, "Vec::insert({0}, {1}, {2})");
            assert!(early.is_empty(), "{call}");
        }
    }

    #[test]
    fn a_closure_that_rust_copies_is_not_moved() {
        for (closure, bound) in [("copied", vec![2]), ("moved", vec![])] {
            let call =
                format!("(apply! (mut v) {closure} (do (local g {closure}) (push! v 1) (g 1)))");
            let early = OrderFixture::bound_early(&call, "{0}.insert({1}(1), {2})");
            assert_eq!(early, bound, "{call}");
        }
    }

    #[test]
    fn an_argument_runs_before_an_assigned_value_if_either_moves_a_local_of_both() {
        for origin in [TextOrigin::Written, TextOrigin::Embedded] {
            for call in [
                "(grow! (mut v) (:size c) (take! (mut w) c))",
                "(grow! (mut v) (take! (mut w) c) (:size c))",
            ] {
                let early = OrderFixture::bound_early_from(origin, call, "{0}[{1}] = {2}");
                assert_eq!(early, [1], "{call}");
            }
        }
    }

    #[test]
    fn an_index_that_changes_the_indexed_place_runs_early() {
        let early = OrderFixture::bound_early(OrderFixture::CHANGED_LATER, "{0}[{2}] = 1");
        assert_eq!(early, [2]);
    }

    #[test]
    fn an_assigned_value_may_change_the_place_it_is_assigned_to() {
        for template in ["{0}[{1}] = {2}", "{0}[{1}] += {2}", "*{0} = {2}"] {
            let early =
                OrderFixture::bound_early(OrderFixture::CHANGED_BY_ITS_LAST_ARGUMENT, template);
            assert!(early.is_empty(), "{template}");
        }
    }

    #[test]
    fn a_value_that_follows_a_use_of_its_place_runs_early() {
        for template in [
            "{{ let last = {0}.pop(); let other = {2}; last.unwrap_or(other) }}",
            "{0}.drain(..={2}).count()",
            "{{ {0}.push(5); w[0] = {2}; }}",
            "{{ {0}.push(5); let one: usize = {2}; }}",
        ] {
            let early =
                OrderFixture::bound_early(OrderFixture::CHANGED_BY_ITS_LAST_ARGUMENT, template);
            assert_eq!(early, [2], "{template}");
        }
    }

    #[test]
    fn an_argument_that_meets_the_changes_of_an_assigned_value_runs_before_it() {
        for call in [
            "(grow! (mut v) (more! (mut w)) (len w))",
            "(grow! (mut v) (len w) (more! (mut w)))",
            "(grow! (mut v) n (more-of! (mut w) (mut n)))",
        ] {
            let early = OrderFixture::bound_early(call, "{0}[{1}] = {2}");
            assert_eq!(early, [1], "{call}");
        }
    }

    #[test]
    fn an_argument_with_an_effect_runs_before_an_assigned_value_with_one() {
        let template = "{0}[{1}] = {2}";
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
    fn an_argument_that_the_template_may_skip_or_repeat_stays_in_the_call() {
        for template in [
            "{0}.is_empty() && {1} > {2}",
            "{0}.pop().unwrap_or_else(|| {2})",
            "if {0}.is_empty() {{ {1} }} else {{ {2} }}",
            "{{ let kept: bool = {0}.is_empty(); if kept {{ {2} }} }}",
            "for _ in 0..2 {{ {0}.push({2}) }}",
        ] {
            let early =
                OrderFixture::bound_early(OrderFixture::CHANGED_BY_ITS_LAST_ARGUMENT, template);
            assert!(early.is_empty(), "{template}");
        }
    }

    #[test]
    fn an_argument_never_passes_an_effect_that_stays_in_the_text() {
        let template = "{0}.push_or(|| {1}, {2})";
        for (call, bound) in [
            (OrderFixture::CHANGED_BY_ITS_LAST_ARGUMENT, vec![2]),
            ("(grow! (mut v) (more! (mut w)) (more! (mut v)))", vec![]),
            (OrderFixture::CHANGED_BESIDE_ITS_VALUE, vec![]),
        ] {
            assert_eq!(OrderFixture::bound_early(call, template), bound, "{call}");
        }
    }

    #[test]
    fn a_call_binds_none_early_if_the_text_uses_the_place_of_one() {
        for template in ["{0}.insert({1}.abs(), {2})", "{0}.insert({1}, {2}.abs())"] {
            let early = OrderFixture::bound_early(OrderFixture::CHANGED_LATER, template);
            assert!(early.is_empty(), "{template}");
        }
    }

    #[test]
    fn a_call_binds_none_early_if_one_is_a_reference() {
        let call = "(grow! (same! (mut v)) (more! (mut w)) (more! (mut w)))";
        assert!(OrderFixture::bound_early(call, "{0}[{1}] = {2}").is_empty());
    }

    #[test]
    fn a_template_whose_arguments_the_emitter_saves_binds_none_early() {
        for (template, bound) in [
            ("{0}.insert({1}, {2})", vec![1, 2]),
            ("{{ {0}.clear(); {0}.insert({1}, {2}); }}", vec![]),
            ("{0}.insert({2}, {1})", vec![]),
            ("{{ *{0} = w; w.insert({1}, {2}); *{0} = w; }}", vec![1, 2]),
            ("{{ {0}[0] = 1; {0}[{1}] = {2}; }}", vec![]),
            ("{{ *{0}[0] = 1; *{0}[{1}] = {2}; }}", vec![]),
            ("*{0}.at({2}, {1})", vec![]),
        ] {
            let early = OrderFixture::bound_early(OrderFixture::CHANGED_LATER, template);
            assert_eq!(early, bound, "{template}");
        }
    }

    #[test]
    fn a_template_of_the_compiler_binds_early_only_for_a_shared_local() {
        let template = "{0}[{1}] = {2}";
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
    fn a_call_that_lends_no_place_is_ordered_only_in_a_written_template() {
        let call = "(grow! (same! (mut v)) (more! (mut w)) (len w))";
        for (origin, bound) in [
            (TextOrigin::Written, vec![1]),
            (TextOrigin::Embedded, vec![]),
        ] {
            let early = OrderFixture::bound_early_from(origin, call, "w[{1}] = {2}");
            assert_eq!(early, bound, "{call}");
        }
    }

    #[test]
    fn the_emitter_saves_the_arguments_beside_a_dereferenced_reference() {
        let template = "{{ *{0} = w; {1}.insert({2}); *{0} = w; }}";
        let early = OrderFixture::bound_early("(grow! r 0 (more! r))", template);
        assert!(early.is_empty());
    }

    #[test]
    fn a_compared_value_is_not_an_assigned_one() {
        for template in ["{0}.len() == {2}", "{0}.len() <= {2}"] {
            let early = OrderFixture::bound_early(OrderFixture::CHANGED_LATER, template);
            assert_eq!(early, [2], "{template}");
        }
    }

    #[test]
    fn a_mut_argument_outside_the_receiver_sends_its_later_readers_early() {
        for template in [
            "Vec::insert({0}, {1}, {2})",
            "Vec::insert({0}, {1}, {&2})",
            "Vec::len({0}) == {2}",
            "*{0} == {2}",
        ] {
            let early = OrderFixture::bound_early(OrderFixture::READ_LATER, template);
            assert_eq!(early, [2], "{template}");
        }
    }

    #[test]
    fn a_reborrowed_mut_local_sends_its_later_readers_early() {
        let early = OrderFixture::bound_early(
            OrderFixture::REBORROW_READ_LATER,
            "Vec::insert({0}, {1}, {2})",
        );
        assert_eq!(early, [2]);
    }

    #[test]
    fn a_reader_of_a_place_that_no_earlier_argument_lends_stays_in_the_call() {
        let early =
            OrderFixture::bound_early(OrderFixture::READ_EARLIER, "Vec::insert({0}, {1}, {2})");
        assert!(early.is_empty());
    }
}
