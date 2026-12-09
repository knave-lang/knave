use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::walked::Walked;
use crate::core::{BindingId, ReferenceKind};
use crate::ownership::definitions::LocalDefinitions;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda};

pub struct ClosureCaptures<'w> {
    lambda: &'w TypedLambda,
}

impl<'w> ClosureCaptures<'w> {
    pub fn of(lambda: &'w TypedLambda) -> Self {
        Self { lambda }
    }

    pub fn is_closure(expr: &TypedExpr) -> bool {
        matches!(expr.kind, TypedExprKind::Fn(_))
    }

    pub fn lend_at(&self, builder: &mut BodyBuilder<'_>, at: PointId) -> Walked {
        let point = builder.join(&[at]);
        let held = self
            .lendings()
            .into_iter()
            .map(|lending| builder.lender(point).lend(lending))
            .fold(Holdings::default(), Holdings::merged);
        Walked::holding(point, held)
    }

    fn lendings(&self) -> Vec<Lending> {
        if self.is_move_closure() {
            return Vec::new();
        }
        let own = LocalDefinitions::default().of(self.lambda);
        let mut captured: Vec<LoanPlace> = Vec::new();
        let mut lendings = Vec::new();
        for (read, place) in self.place_reads() {
            let by_reference = !own.contains(&place.root()) && !self.moves(place.root());
            if by_reference && !captured.contains(&place) {
                captured.push(place.clone());
                lendings.push(Self::shared_lending(read, place));
            }
        }
        lendings
    }

    fn is_move_closure(&self) -> bool {
        self.lambda.facts.returned
    }

    fn moves(&self, capture: BindingId) -> bool {
        let moved = &self.lambda.facts.moved_captures;
        moved.iter().any(|(binding, _)| *binding == capture)
    }

    fn place_reads(&self) -> Vec<(&'w TypedExpr, LoanPlace)> {
        let mut reads = Vec::new();
        for expr in self.lambda.body.expressions() {
            Self::collect_place_reads(expr, &mut reads);
        }
        reads
    }

    fn collect_place_reads(expr: &'w TypedExpr, reads: &mut Vec<(&'w TypedExpr, LoanPlace)>) {
        match LoanPlace::of(expr) {
            Some(place) => reads.push((expr, place)),
            None => {
                for child in expr.children() {
                    Self::collect_place_reads(child, reads);
                }
            }
        }
    }

    fn shared_lending(read: &TypedExpr, place: LoanPlace) -> Lending {
        let shared = <dyn LoanKind>::of(ReferenceKind::Shared);
        Lending::new(place, shared, read.span)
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
}
