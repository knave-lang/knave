use super::observable_effects::ObservableEffects;
use crate::core::{AssignedArguments, BindingId, ParsedTemplate, Piece, RustTemplate, TextOrigin};
use crate::ownership::ChangedLocals;
use crate::types::{ChangedRoot, PassedCall, Type, TypedArgument, TypedExprKind, TypedProgram};

pub(super) struct TemplateCallOrder<'a> {
    template: &'a RustTemplate,
    effects: ObservableEffects<'a>,
    parameters: &'a [Type],
    arguments: &'a [TypedArgument],
}

impl<'a> TemplateCallOrder<'a> {
    const AUTOREF_PLACES: [char; 2] = ['.', '['];
    const ASSIGNMENTS: [&'static str; 6] = ["=", "+=", "-=", "*=", "/=", "%="];
    const ASSIGNMENT: char = '=';
    const EQUALITY: &'static str = "==";
    const COMPARISONS: [&'static str; 4] = ["==", "!=", "<=", ">="];

    pub(super) fn of(
        program: &'a TypedProgram,
        template: &'a RustTemplate,
        PassedCall { callee, arguments }: PassedCall<'a>,
    ) -> Self {
        Self {
            template,
            effects: ObservableEffects::new(program),
            parameters: callee.ty.parameters().unwrap_or_default(),
            arguments,
        }
    }

    pub(super) fn bound_early(&self) -> Vec<usize> {
        let lent = self.lent_roots();
        if (lent.is_empty() && !self.is_written()) || !self.runs_code_beside(&lent) {
            return Vec::new();
        }
        let parsed = ParsedTemplate::parse(&self.template.template)
            .expect("the expansion stage checked the template");
        let overtaken = self.overtaken_by_an_assigned_value(&parsed);
        let in_conflict = self.last_in_conflict(parsed.pieces(), &lent);
        let Some(last) = in_conflict.max(overtaken.last().copied()) else {
            return Vec::new();
        };
        (0..=last)
            .filter(|position| {
                self.runs_code(*position)
                    || self.changes_by(*position, last)
                    || overtaken.contains(position)
            })
            .filter(|position| self.lent_root(*position).is_none())
            .collect()
    }

    fn lent_roots(&self) -> Vec<(usize, BindingId)> {
        (0..self.arguments.len())
            .filter_map(|position| Some((position, self.lent_root(position)?)))
            .collect()
    }

    fn runs_code_beside(&self, lent: &[(usize, BindingId)]) -> bool {
        (0..self.arguments.len()).any(|position| {
            self.runs_code(position) && lent.iter().all(|&(lent_at, _)| lent_at != position)
        })
    }

    fn is_written(&self) -> bool {
        self.template.origin == TextOrigin::Written
    }

    fn overtaken_by_an_assigned_value(&self, template: &ParsedTemplate) -> Vec<usize> {
        if !template.text().contains(Self::ASSIGNMENT) {
            return Vec::new();
        }
        let ordered = self.pairs_that_show_their_order();
        if ordered.is_empty() {
            return Vec::new();
        }
        let assignments = AssignedArguments::all_in(&template.operation());
        ordered
            .into_iter()
            .filter(|&(earlier, later)| {
                (assignments.iter()).any(|assignment| assignment.overtakes(earlier, later))
            })
            .map(|(earlier, _)| earlier)
            .collect()
    }

    fn pairs_that_show_their_order(&self) -> Vec<(usize, usize)> {
        let count = self.arguments.len();
        (0..count)
            .filter(|earlier| self.lent_root(*earlier).is_none())
            .flat_map(|earlier| (earlier + 1..count).map(move |later| (earlier, later)))
            .filter(|&(earlier, later)| self.shows_the_order_of(earlier, later))
            .collect()
    }

    fn shows_the_order_of(&self, earlier: usize, later: usize) -> bool {
        self.interfere(earlier, later)
            || (self.is_written()
                && [earlier, later]
                    .iter()
                    .all(|position| self.has_an_effect(*position)))
    }

    fn has_an_effect(&self, position: usize) -> bool {
        self.effects.may_happen_in(&self.arguments[position].value)
    }

    fn interfere(&self, earlier: usize, later: usize) -> bool {
        let [earlier, later] = [earlier, later].map(|position| &self.arguments[position].value);
        ChangedLocals::in_value(earlier).are_mentioned_by(later)
            || ChangedLocals::in_value(later).are_mentioned_by(earlier)
    }

    fn last_in_conflict(&self, pieces: &[Piece], lent: &[(usize, BindingId)]) -> Option<usize> {
        (0..self.arguments.len()).rfind(|later| {
            self.runs_code(*later)
                && !Self::is_assigned_value(pieces, *later)
                && lent.iter().any(|&(lent_at, root)| {
                    lent_at < *later && self.conflicts(pieces, (lent_at, root), *later)
                })
        })
    }

    fn lent_root(&self, position: usize) -> Option<BindingId> {
        let parameter = self.parameters.get(position);
        ChangedRoot::place_changed_by(&self.arguments[position], parameter)?.place_root()
    }

    fn runs_code(&self, position: usize) -> bool {
        let value = &self.arguments[position].value;
        !matches!(value.kind, TypedExprKind::Leaf(_) | TypedExprKind::Fn(_))
            && value.place_root().is_none()
    }

    fn changes_by(&self, position: usize, last: usize) -> bool {
        let place = self.arguments[position].value.place_root();
        place.is_some_and(|root| (position + 1..=last).any(|later| self.changes(later, root)))
    }

    fn changes(&self, position: usize, root: BindingId) -> bool {
        ChangedLocals::in_value(&self.arguments[position].value).contains(root)
    }

    fn conflicts(
        &self,
        pieces: &[Piece],
        (lent_at, root): (usize, BindingId),
        later: usize,
    ) -> bool {
        if Self::is_autoref_place(pieces, lent_at) {
            self.changes(later, root)
        } else {
            self.arguments[later].value.mentions_local(root)
        }
    }

    fn is_assigned_value(pieces: &[Piece], position: usize) -> bool {
        pieces.windows(2).any(|pair| match pair {
            [Piece::Literal(before), Piece::Placeholder { index, .. }] => {
                *index == position && Self::ends_with_an_assignment(before.trim_end())
            }
            _ => false,
        })
    }

    fn ends_with_an_assignment(before: &str) -> bool {
        before.ends_with('=')
            && !Self::COMPARISONS
                .iter()
                .any(|operator| before.ends_with(operator))
    }

    fn is_autoref_place(pieces: &[Piece], position: usize) -> bool {
        pieces
            .iter()
            .enumerate()
            .filter(|(_, piece)| {
                matches!(piece, Piece::Placeholder { index, .. } if *index == position)
            })
            .all(|(at, _)| match pieces.get(at + 1) {
                Some(Piece::Literal(after)) => Self::places(after.trim_start()),
                _ => false,
            })
    }

    fn places(after: &str) -> bool {
        after.starts_with(Self::AUTOREF_PLACES) || Self::assigns(after)
    }

    fn assigns(after: &str) -> bool {
        !after.starts_with(Self::EQUALITY)
            && Self::ASSIGNMENTS
                .iter()
                .any(|operator| after.starts_with(operator))
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateCallOrder;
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
                "(type more! (fn ((mut (vec int))) int))\n(defn more! (v) (push! v 1) 1)\n(type more-of! (fn ((mut (vec int)) (mut int)) int))\n(defn more-of! (v n) (push! v 1) (set! n 2) 1)\n(type same! (fn ((mut (vec int))) (mut (vec int))))\n(defn same! (v) v)\n(def grow! (rust \"{{0}}.insert({{1}}, {{2}})\" (fn ((mut (vec int)) int int) unit)))\n(defn main ()\n  (local v (vec 1))\n  (local w (vec 1))\n  (local n 1)\n  (local r (mut v))\n  (local grown {call})\n  (println (len w) n))"
            ));
            let grown = source.bound("grown");
            let call = PassedCall::of(grown).expect("the value is a call");
            let hole = TypeExpr::new(TypeExprKind::Hole, grown.span);
            let template = RustTemplate::without_clauses(template, hole, origin);
            TemplateCallOrder::of(source.program(), &template, call).bound_early()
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
    fn an_index_that_changes_the_indexed_place_runs_early() {
        let early = OrderFixture::bound_early(OrderFixture::CHANGED_LATER, "{0}[{2}] = {1}");
        assert_eq!(early, [1, 2]);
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
            ("(grow! (mut v) (more! (mut w)) 7)", vec![]),
            ("(grow! (mut v) n (more! (mut w)))", vec![]),
            ("(grow! (same! (mut v)) 0 (more! (mut w)))", vec![0]),
        ] {
            assert_eq!(OrderFixture::bound_early(call, template), bound, "{call}");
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
    fn a_compared_value_is_not_an_assigned_one() {
        for template in ["{0}.len() == {2}", "{0}.len() <= {2}"] {
            let early = OrderFixture::bound_early(OrderFixture::CHANGED_LATER, template);
            assert_eq!(early, [1, 2], "{template}");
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
