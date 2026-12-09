use rustc_hash::FxHashSet;

use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::walked::Walked;
use crate::core::ReferenceKind;
use crate::ownership::definitions::LocalDefinitions;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct ClosureCaptures<'w> {
    lambda: &'w TypedLambda,
}

impl<'w> ClosureCaptures<'w> {
    pub fn of(lambda: &'w TypedLambda) -> Self {
        Self { lambda }
    }

    pub fn keeps_loans(expr: &TypedExpr) -> bool {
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
        if self.captures_by_value() {
            return Vec::new();
        }
        let own = LocalDefinitions::default().of(self.lambda);
        let mut captured = FxHashSet::default();
        self.local_reads()
            .into_iter()
            .filter_map(|read| Some((read, LoanPlace::of(read)?)))
            .filter(|(_, place)| !own.contains(&place.root()) && captured.insert(place.root()))
            .map(|(read, place)| Self::shared_lending(read, place))
            .collect()
    }

    fn captures_by_value(&self) -> bool {
        self.lambda.facts.returned || self.lambda.facts.moved_capture.is_some()
    }

    fn local_reads(&self) -> Vec<&'w TypedExpr> {
        let mut reads = Vec::new();
        for expr in self.lambda.body.expressions() {
            Self::collect_local_reads(expr, &mut reads);
        }
        reads
    }

    fn collect_local_reads(expr: &'w TypedExpr, reads: &mut Vec<&'w TypedExpr>) {
        if Self::reads_a_local(expr) {
            reads.push(expr);
        }
        for child in expr.children() {
            Self::collect_local_reads(child, reads);
        }
    }

    fn reads_a_local(expr: &TypedExpr) -> bool {
        matches!(expr.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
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
}
