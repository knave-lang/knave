use std::mem;

use super::access::{Access, Borrowing, Capture, CopiedRead};
use super::body_builder::BodyBuilder;
use super::capture_holding::CaptureHolding;
use super::closure_parts::ClosureParts;
use super::copied_closures::CopiedClosures;
use super::held_value::HeldRole;
use super::holdings::{CaptureLoans, Holdings};
use super::lender::Lender;
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_origin::LoanOrigin;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::loan_terms::LoanTerms;
use super::moved_part::MovedPart;
use super::moving::Moving;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::reached_part::ReachedPart;
use super::walked::Walked;
use crate::core::ReferenceKind;
use crate::types::TypedLambda;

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
        let ClosureParts {
            lent,
            taken,
            possibly_taken,
            ..
        } = ClosureParts::of(self.lambda, self.rules);
        let result_captures = &self.lambda.facts.captures_of_results().all;
        let (mut kept, mut others): (Vec<_>, Vec<_>) = self
            .with_settled_holdings(lent, &builder.closures().copied)
            .partition(|part| result_captures.contains(&part.place().root()));
        others.extend(self.replaced_by_copies(&mut kept));
        let mut lender = builder.lender(point);
        let loans = CaptureLoans {
            result_captures: self.lend_all(&mut lender, &kept),
            others: self.lend_all(&mut lender, &others),
        };
        let held = self.taken_into(&mut lender, taken, &Capture);
        let possibly_held = self.taken_into(&mut lender, possibly_taken, &Borrowing);
        let held = held.merged(possibly_held);
        Walked::holding(point, Holdings::from(loans).merged(held))
    }

    fn with_settled_holdings<'l>(
        &self,
        parts: Vec<ReachedPart<'l>>,
        copied: &CopiedClosures<'_>,
    ) -> impl Iterator<Item = ReachedPart<'l>> {
        (parts.into_iter()).map(|part| match part.holding() {
            CaptureHolding::OwnedUnlessCopied if self.owns(&part, copied) => {
                part.held_as(CaptureHolding::Owned)
            }
            CaptureHolding::OwnedUnlessCopied => part.held_as(CaptureHolding::Borrowed),
            CaptureHolding::Borrowed | CaptureHolding::Owned => part,
        })
    }

    fn owns(&self, part: &ReachedPart<'_>, copied: &CopiedClosures<'_>) -> bool {
        self.rules.type_moves().moving(part.captured()) == Some(Moving::WithItsClosures)
            && !copied.contain(part.place().root())
    }

    fn replaced_by_copies<'l>(&self, kept: &mut [ReachedPart<'l>]) -> Vec<ReachedPart<'l>> {
        let copied = &self.lambda.facts.captures_of_results().copied;
        (kept.iter_mut())
            .filter(|part| copied.contains(&part.place().root()))
            .map(|part| {
                let copy = part.clone().held_as(CaptureHolding::Owned);
                mem::replace(part, copy)
            })
            .collect()
    }

    fn taken_into(
        &self,
        lender: &mut Lender<'_>,
        parts: Vec<ReachedPart<'_>>,
        access: &'static dyn Access,
    ) -> Holdings {
        let held = self.values_held_by(lender, &parts);
        for part in parts {
            self.take(lender, part, access);
        }
        held
    }

    fn take(&self, lender: &mut Lender<'_>, part: ReachedPart<'_>, access: &'static dyn Access) {
        let moving = self.rules.type_moves().moving(part.captured());
        let span = part.span();
        let place = part.into_place();
        match moving {
            Some(moving) => lender.move_out(MovedPart {
                place,
                access,
                moving,
                span,
            }),
            None => lender.access(PlaceAccess::new(place, &CopiedRead, span)),
        }
    }

    fn lend_all(&self, lender: &mut Lender<'_>, parts: &[ReachedPart<'_>]) -> Holdings {
        let captured = self.values_held_by(lender, parts);
        Self::lendings(parts)
            .into_iter()
            .map(|lending| lender.lend(lending))
            .fold(captured, Holdings::merged)
    }

    fn values_held_by(&self, lender: &mut Lender<'_>, parts: &[ReachedPart<'_>]) -> Holdings {
        let holders = (parts.iter())
            .filter(|part| self.rules.borrow_holding_types().include(part.captured()));
        let mut held = Holdings::default();
        for part in holders {
            let value = Holdings::from(HeldRole::Enclosed.of(part.place().root()));
            lender.receive(&value, part.span());
            held = held.merged(value);
        }
        held
    }

    fn lendings(parts: &[ReachedPart<'_>]) -> Vec<Lending> {
        let mut lent: Vec<&LoanPlace> = Vec::new();
        let mut lendings = Vec::new();
        for part in parts {
            if !lent.contains(&part.place()) {
                lent.push(part.place());
                let kind = Self::strongest_kind(parts, part.place());
                let lending = Lending::new(part.place().clone(), kind, part.span());
                lendings.push(lending.on(LoanTerms {
                    origin: Self::origin(parts, part.place()),
                    ..LoanTerms::default()
                }));
            }
        }
        lendings
    }

    fn origin(parts: &[ReachedPart<'_>], place: &LoanPlace) -> LoanOrigin {
        let mut overlapping = parts.iter().filter(|part| part.place().overlaps(place));
        if overlapping.any(|part| part.holding() == CaptureHolding::Owned) {
            LoanOrigin::OwnedCapture
        } else {
            LoanOrigin::Capture
        }
    }

    fn strongest_kind(parts: &[ReachedPart<'_>], place: &LoanPlace) -> &'static dyn LoanKind {
        let changed = parts
            .iter()
            .any(|part| part.is_changed() && part.place().overlaps(place));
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
