use super::body_builder::BodyBuilder;
use super::capture_uses::{CaptureUse, CaptureUses};
use super::held_value::HeldValue;
use super::holdings::{CaptureLoans, Holdings};
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::{LoanPlace, RootTie};
use super::loan_rules::LoanRules;
use super::point_id::PointId;
use super::walked::Walked;
use crate::core::{BindingId, ReferenceKind};
use crate::ownership::definitions::LocalDefinitions;
use crate::types::{PassedCall, TypedExpr, TypedLambda};

pub struct ClosureCaptures<'w> {
    lambda: &'w TypedLambda,
    rules: &'w LoanRules<'w>,
}

impl<'w> ClosureCaptures<'w> {
    pub fn of(lambda: &'w TypedLambda, rules: &'w LoanRules<'w>) -> Self {
        Self { lambda, rules }
    }

    pub fn lend_at(&self, builder: &mut BodyBuilder<'_>, at: PointId) -> Walked {
        let point = builder.join(&[at]);
        let (kept, others) = self.uses_split_by_result_captures();
        let loans = CaptureLoans {
            result_captures: Self::lend_all(builder, point, Self::lendings(&kept)),
            others: Self::lend_all(builder, point, Self::lendings(&others)),
        };
        let held = self.held_references();
        Walked::holding(point, Holdings::from(loans).merged(held))
    }

    fn held_references(&self) -> Holdings {
        let own = LocalDefinitions::default().of(self.lambda);
        (CaptureUses::in_body_of(self.lambda).into_iter())
            .filter(|captured| !own.contains(&captured.place.root()))
            .map(|captured| self.held_by(&captured))
            .fold(Holdings::default(), Holdings::merged)
    }

    fn held_by(&self, captured: &CaptureUse<'_>) -> Holdings {
        let holding = self.rules.borrow_holding_types();
        let stored = self.rules.stored_references();
        let reads_a_part_that_holds_nothing = (captured.reader)
            .is_some_and(|reader| self.reads_a_field(reader) && !holding.include(&reader.ty));
        if reads_a_part_that_holds_nothing
            || !holding.include(stored.type_of_the_place(captured.read))
        {
            return Holdings::default();
        }
        let root = Holdings::from(HeldValue::of(captured.place.root()));
        stored.held_by(captured.read, root)
    }

    fn reborrows(&self, captured: &CaptureUse<'_>) -> bool {
        (self.rules.stored_references().parts()).are_read_through(captured.read)
            && (captured.reader).is_some_and(|reader| {
                PassedCall::of(reader)
                    .is_some_and(|call| self.passes_a_reference_on(&call, captured))
            })
    }

    fn passes_a_reference_on(&self, call: &PassedCall<'_>, captured: &CaptureUse<'_>) -> bool {
        (call.arguments.iter())
            .position(|argument| std::ptr::eq(&raw const argument.value, captured.read))
            .is_some_and(|position| self.rules.ties().reborrows(call.callee, position))
    }

    fn reads_a_field(&self, reader: &TypedExpr) -> bool {
        PassedCall::of(reader).is_some_and(|call| self.rules.ties().reads_a_field(call.callee))
    }

    fn lend_all(builder: &mut BodyBuilder<'_>, point: PointId, lendings: Vec<Lending>) -> Holdings {
        lendings
            .into_iter()
            .map(|lending| builder.lender(point).lend(lending))
            .fold(Holdings::default(), Holdings::merged)
    }

    fn uses_split_by_result_captures(&self) -> (Vec<CaptureUse<'w>>, Vec<CaptureUse<'w>>) {
        let result_captures = self.lambda.facts.result_captures();
        self.captured_uses()
            .into_iter()
            .partition(|captured| result_captures.contains(&captured.place.root()))
    }

    fn captured_uses(&self) -> Vec<CaptureUse<'w>> {
        if self.is_move_closure() {
            self.copied_uses()
        } else {
            self.uses_by_reference()
        }
    }

    fn lendings(uses: &[CaptureUse<'_>]) -> Vec<Lending> {
        let mut lent: Vec<&LoanPlace> = Vec::new();
        let mut lendings = Vec::new();
        for captured in uses {
            if !lent.contains(&&captured.place) {
                lent.push(&captured.place);
                let kind = Self::strongest_kind(uses, &captured.place);
                lendings.push(Lending::new(captured.place.clone(), kind, captured.span));
            }
        }
        lendings
    }

    fn is_move_closure(&self) -> bool {
        self.lambda.facts.is_move
    }

    fn copied_uses(&self) -> Vec<CaptureUse<'w>> {
        let copied = self.lambda.facts.copied_captures();
        CaptureUses::in_body_of(self.lambda)
            .into_iter()
            .filter(|captured| copied.contains(&captured.place.root()))
            .map(|captured| CaptureUse {
                place: captured.place.tied(RootTie::Outlives),
                ..captured
            })
            .collect()
    }

    fn uses_by_reference(&self) -> Vec<CaptureUse<'w>> {
        let own = LocalDefinitions::default().of(self.lambda);
        CaptureUses::in_body_of(self.lambda)
            .into_iter()
            .filter(|captured| {
                let root = captured.place.root();
                !own.contains(&root) && !self.moves(root)
            })
            .map(|captured| CaptureUse {
                place: if self.reborrows(&captured) {
                    captured.place.tied(RootTie::Outlives)
                } else {
                    self.place_lent_by(&captured).tied(RootTie::Captured)
                },
                ..captured
            })
            .collect()
    }

    fn place_lent_by(&self, captured: &CaptureUse<'_>) -> LoanPlace {
        (self
            .rules
            .stored_references()
            .parts()
            .place_of(captured.read))
        .expect("a capture is read from a place")
    }

    fn moves(&self, capture: BindingId) -> bool {
        let moved = &self.lambda.facts.moved_captures;
        moved.iter().any(|(binding, _)| *binding == capture)
    }

    fn strongest_kind(uses: &[CaptureUse<'_>], place: &LoanPlace) -> &'static dyn LoanKind {
        let changed = uses.iter().any(|captured| {
            captured.kind == ReferenceKind::Mutable && captured.place.overlaps(place)
        });
        let kind = if changed {
            ReferenceKind::Mutable
        } else {
            ReferenceKind::Shared
        };
        <dyn LoanKind>::of(kind)
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::loans::loan_source::LoanSource;

    struct CaptureFixture;

    impl CaptureFixture {
        fn change_of_base_in(body: &str) -> String {
            Self::change_of_base_from("10", body)
        }

        fn change_of_base_from(initial: &str, body: &str) -> String {
            let text =
                format!("(defn keep (s) s)\n\n(defn main ()\n  (local base {initial})\n{body})");
            LoanSource::new(&text).line_of("change `base`")
        }
    }

    #[test]
    fn a_closure_held_in_a_local_holds_a_loan_on_what_it_reads() {
        let line = CaptureFixture::change_of_base_in(
            "  (local show (fn () base))\n  (set! base 20)\n  (println (show))",
        );
        assert!(line.ends_with("held by `show`"), "{line}");
    }

    #[test]
    fn a_closure_used_before_the_change_holds_no_live_loan() {
        let line = CaptureFixture::change_of_base_in(
            "  (local show (fn () base))\n  (println (show))\n  (set! base 20)",
        );
        assert!(line.ends_with("no live loan"), "{line}");
    }

    #[test]
    fn a_closure_lends_nothing_it_binds_itself() {
        let line = CaptureFixture::change_of_base_in(
            "  (local show (fn (base) base))\n  (set! base 20)\n  (println (show 1))",
        );
        assert!(line.ends_with("no live loan"), "{line}");
    }

    #[test]
    fn a_closure_that_moves_a_capture_lends_nothing() {
        let line = CaptureFixture::change_of_base_from(
            "(str \"a\")",
            "  (local take (fn () (keep base)))\n  (set! base (str \"b\"))\n  (println (take))",
        );
        assert!(line.ends_with("no live loan"), "{line}");
    }

    #[test]
    fn a_returned_closure_lends_nothing() {
        let source = LoanSource::new(
            "(defn make ()\n  (local base 10)\n  (local show (fn () base))\n  (set! base 20)\n  show)\n\n(defn main ()\n  (println ((make))))",
        );
        let line = source.line_of("change `base`");
        assert!(line.ends_with("no live loan"), "{line}");
    }

    #[test]
    fn a_closure_lends_only_the_field_it_reads() {
        let source = LoanSource::new(
            "(defstruct car :make string :year i64)\n\n(defn main ()\n  (local c (->car :make (str \"a\") :year 1))\n  (local show (fn () (len (:make c))))\n  (set! (:year c) 2)\n  (println (show) (:year c)))",
        );
        let line = source.line_of("change `c.year`");
        assert!(
            line.ends_with("`c.make` lent at 5:27, held by `show`"),
            "{line}"
        );
    }

    #[test]
    fn a_closure_reading_one_place_twice_lends_it_once() {
        let source = LoanSource::new(
            "(defn main ()\n  (local base 10)\n  (local show (fn () (+ base base)))\n  (println (show)))",
        );
        assert_eq!(source.report().matches("borrow `base`").count(), 1);
    }

    #[test]
    fn a_closure_passed_to_a_call_leaves_no_loan_on_the_result() {
        let line = CaptureFixture::change_of_base_in(
            "  (local v (vec 1 2))\n  (local hit (find v (fn (x) (> x base))))\n  (set! base 5)\n  (prn hit)",
        );
        assert!(!line.contains("`base` lent"), "{line}");
    }

    #[test]
    fn a_closure_that_moves_one_capture_lends_the_others() {
        let line = CaptureFixture::change_of_base_from(
            "10",
            "  (local name (str \"a\"))\n  (local take (fn () (println base) (keep name)))\n  (set! base 20)\n  (println (take))",
        );
        assert!(line.ends_with("held by `take`"), "{line}");
    }

    #[test]
    fn a_closure_that_changes_a_capture_lends_it_as_mut() {
        let source = LoanSource::new(
            "(defn main ()\n  (local count 0)\n  (local bump (fn () (set! count (+ count 1))))\n  (bump)\n  (println count)\n  (bump))",
        );
        let line = source.line_of("borrow `count`");
        assert!(
            line.ends_with("mut `count` lent at 3:28, held by `bump`"),
            "{line}"
        );
    }

    #[test]
    fn a_closure_that_changes_one_field_lends_the_other_shared() {
        let source = LoanSource::new(
            "(defstruct car :make string :year i64)\n\n(defn main ()\n  (local c (->car :make (str \"a\") :year 1))\n  (local age (fn () (set! (:year c) (len (:make c)))))\n  (age)\n  (println (:make c))\n  (age))",
        );
        let line = source.line_of("7:12 borrow `c.make`");
        assert!(
            line.ends_with(
                "mut `c.year` lent at 5:27, held by `age`; `c.make` lent at 5:42, held by `age`"
            ),
            "{line}"
        );
    }

    #[test]
    fn an_alias_of_a_closure_holds_its_loans() {
        let line = CaptureFixture::change_of_base_in(
            "  (local show (fn () base))\n  (local again show)\n  (set! base 20)\n  (println (again))",
        );
        assert!(line.contains("held by `again`"), "{line}");
    }

    #[test]
    fn a_closure_chosen_by_a_branch_holds_its_loans() {
        let line = CaptureFixture::change_of_base_in(
            "  (local flag true)\n  (local show (if flag (fn () base) (fn () 0)))\n  (set! base 20)\n  (println (show))",
        );
        assert!(line.ends_with("held by `show`"), "{line}");
    }

    #[test]
    fn a_closure_that_ends_a_do_holds_its_loans() {
        let line = CaptureFixture::change_of_base_in(
            "  (local show (do (println 1) (fn () base)))\n  (set! base 20)\n  (println (show))",
        );
        assert!(line.ends_with("held by `show`"), "{line}");
    }

    #[test]
    fn a_named_closure_passed_to_a_call_leaves_no_loan_on_its_result() {
        let line = CaptureFixture::change_of_base_in(
            "  (local v (vec 1 2))\n  (local above (fn (x) (> (deref x) base)))\n  (local hit (find v above))\n  (set! base 5)\n  (prn hit)",
        );
        assert!(!line.contains("`base` lent"), "{line}");
    }

    #[test]
    fn a_named_closure_kept_by_an_iterator_lends_to_it() {
        let line = CaptureFixture::change_of_base_in(
            "  (local v (vec 1 2))\n  (local above (fn (x) (> (deref x) base)))\n  (local kept (filter (iter v) above))\n  (set! base 5)\n  (prn (count kept))",
        );
        assert!(
            line.contains("`base` lent at 6:37, held by `kept`"),
            "{line}"
        );
    }

    #[test]
    fn a_returned_closure_that_calls_a_closure_argument_keeps_its_loans() {
        let source = LoanSource::new(
            "(defn wrap (f) (fn () (f)))\n\n(defn main ()\n  (local base 10)\n  (local show (fn () base))\n  (local wrapped (wrap show))\n  (set! base 20)\n  (println (wrapped)))",
        );
        let line = source.line_of("change `base`");
        assert!(line.ends_with("held by `wrapped`"), "{line}");
    }

    #[test]
    fn a_consumed_iterator_leaves_its_closure_captures_free() {
        let source = LoanSource::new(
            "(defn main ()\n  (local limit 2020)\n  (local years (vec 2019 2024))\n  (local picked (collect (filter (iter years) (fn (year) (> (deref year) limit)))))\n  (set! limit 5)\n  (prn picked limit))",
        );
        let line = source.line_of("change `limit`");
        assert!(!line.contains("`limit` lent"), "{line}");
    }

    #[test]
    fn a_consumed_iterator_local_leaves_its_closure_captures_free() {
        let source = LoanSource::new(
            "(defn main ()\n  (local limit 2020)\n  (local years (vec 2019 2024))\n  (local kept (filter (iter years) (fn (year) (> (deref year) limit))))\n  (local picked (collect kept))\n  (set! limit 5)\n  (prn picked limit))",
        );
        let line = source.line_of("change `limit`");
        assert!(!line.contains("`limit` lent"), "{line}");
    }
}
