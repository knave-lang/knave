use super::body_builder::BodyBuilder;
use super::body_facts::BodyFacts;
use super::built_value_walk::BuiltValueWalk;
use super::call_site::CallSite;
use super::call_walk::CallWalk;
use super::closure::Closure;
use super::closure_captures::ClosureCaptures;
use super::expression_walk::ExpressionWalk;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::loop_walk::LoopWalk;
use super::lost_borrows::LostBorrows;
use super::place_holdings::PlaceHoldings;
use super::place_walk::PlaceWalk;
use super::point_id::PointId;
use super::walked::Walked;
use crate::core::ReferenceKind;
use crate::ownership::loan_slots::{
    ElidedLifetimes, PatternLinks, Signature, SignatureLinks, SlotLinks, SlotMove,
};
use crate::source::Span;
use crate::types::{
    PassedCall, Type, TypedArm, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedMatch, TypedPattern, TypedStructExpr,
};

pub struct BodyWalk<'w> {
    rules: &'w LoanRules<'w>,
    builder: BodyBuilder<'w>,
    closures: Vec<Closure<'w>>,
    held_by_a_lost_borrow: Holdings,
}

impl<'w> BodyWalk<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self {
            rules,
            builder: BodyBuilder::default(),
            closures: Vec::new(),
            held_by_a_lost_borrow: Holdings::default(),
        }
    }

    pub fn walk(mut self, lambda: &'w TypedLambda) -> BodyFacts<'w> {
        let tail = self.block(&lambda.body, PointId::ENTRY);
        self.builder.into_facts(tail.held, self.closures)
    }

    pub fn walk_beside(
        mut self,
        call: PassedCall<'w>,
        closure: usize,
        item: &Type,
    ) -> BodyFacts<'w> {
        let site = CallSite::new(call.callee, call.arguments, self.rules);
        let links: Vec<SlotLinks> = (0..call.arguments.len())
            .map(|position| self.links_to_an_item(&site, position, item))
            .collect();
        let (_, passed) = CallWalk::new(&mut self, site).passed(PointId::ENTRY);
        let beside = (passed.into_iter().zip(&links).enumerate())
            .filter(|(position, _)| *position != closure)
            .map(|(_, (passed, links))| passed.all().moved(links))
            .fold(Holdings::default(), Holdings::merged);
        self.builder.into_facts(beside, self.closures)
    }

    fn links_to_an_item(&self, site: &CallSite<'w>, position: usize, item: &Type) -> SlotLinks {
        let signature = Signature {
            parameters: site.parameter(position).into_iter().collect(),
            result: item,
            elided: ElidedLifetimes::MatchByDepth,
        };
        SignatureLinks::new(&signature, self.rules.fields().parts().slots()).parameter_links(0)
    }

    fn expr_holding(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        match &expr.kind {
            TypedExprKind::Leaf(_) | TypedExprKind::Fn(_) => self.value(expr, at),
            TypedExprKind::Borrow(kind, inner) => self.borrowed(*kind, inner, at),
            TypedExprKind::Deref(reference) => self.dereferenced(reference, at),
            TypedExprKind::Struct(TypedStructExpr::Field(..)) => self.field_read(expr, at),
            _ => self.computed(expr, at),
        }
    }

    fn computed(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        match &expr.kind {
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                self.call(CallSite::new(callee, arguments, self.rules()), at)
            }
            TypedExprKind::Recur(arguments) => LoopWalk::new(self).recur(arguments, at),
            TypedExprKind::Control(control) => self.control(control, at),
            _ => BuiltValueWalk::new(self).walk(expr, at),
        }
    }

    fn value(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                let point = self.builder.read(at, *binding, expr.span);
                Walked::holding(point, Holdings::from(HeldValue::of(*binding)))
            }
            TypedExprKind::Fn(lambda) => {
                self.closures.push(Closure::new(lambda, expr.span));
                ClosureCaptures::of(lambda).lend_at(&mut self.builder, at)
            }
            _ => Walked::at(at),
        }
    }

    fn call(&mut self, site: CallSite<'w>, at: PointId) -> Walked {
        match site.repeated_lambda() {
            Some(lambda) => LoopWalk::new(self).repeated(lambda, site.arguments(), at),
            None => CallWalk::new(self, site).walk(at),
        }
    }

    fn borrowed(&mut self, kind: ReferenceKind, inner: &'w TypedExpr, at: PointId) -> Walked {
        let read = PlaceWalk::new(self).walk(inner, at);
        let held = Walked::holding(
            read.end,
            if self.rules.borrow_holding_types().is_a_view(&inner.ty) {
                read.held.reference()
            } else {
                read.held.borrowed()
            },
        );
        match LoanPlace::of(inner) {
            Some(place) => self.lend_after(
                held,
                Lending::new(place, <dyn LoanKind>::of(kind), inner.span),
            ),
            None => held,
        }
    }

    fn dereferenced(&mut self, reference: &'w TypedExpr, at: PointId) -> Walked {
        let read = self.expr(reference, at);
        Walked::holding(read.end, read.held.moved(&SlotMove::TO_THE_REFERENT.into()))
    }

    fn field_read(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        let walked = PlaceWalk::new(self).walk(expr, at);
        let fields = self.rules.fields();
        let held = if self.reborrows(expr, &walked.held) {
            walked.held.reference()
        } else {
            walked.held.read()
        };
        let read = Walked::holding(walked.end, held);
        match LoanPlace::of(expr).filter(|_| expr.ty.is_reference()) {
            Some(place) if fields.reads_through_a_stored_reference(expr) => {
                self.read_after(read, place, expr.span)
            }
            Some(place) => {
                let shared = <dyn LoanKind>::of(ReferenceKind::Shared);
                self.lend_after(read, Lending::new(place, shared, expr.span))
            }
            None => read,
        }
    }

    fn reborrows(&self, read: &TypedExpr, held: &PlaceHoldings) -> bool {
        read.ty.is_reference() && !held.is_empty() && !self.rules.fields().copies_a_reference(read)
    }

    fn read_after(&mut self, read: Walked, place: LoanPlace, span: Span) -> Walked {
        let point = self.builder.join(&[read.end]);
        self.builder.lender(point).read(place, span);
        Walked::holding(point, read.held)
    }

    fn control(&mut self, control: &'w TypedControl, at: PointId) -> Walked {
        match control {
            TypedControl::Block(block) => self.block(block, at),
            TypedControl::If(condition, then, otherwise) => {
                let decided = self.expr(condition, at);
                let branches = [
                    self.expr(then, decided.end),
                    self.expr(otherwise, decided.end),
                ];
                self.joined(branches)
            }
            TypedControl::Match(matched) => self.matched(matched, at),
        }
    }

    fn matched(&mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let value = self.expr(&matched.value, at);
        let arms: Vec<Walked> = matched
            .arms
            .iter()
            .map(|arm| {
                let bound = self.builder.join(&[value.end]);
                if let Some(place) = self.moved_by(arm, &matched.value) {
                    self.builder
                        .lender(bound)
                        .move_out(place, matched.value.span);
                }
                self.bind(&arm.pattern, (&matched.value.ty, &value.held), bound);
                self.block(&arm.body, bound)
            })
            .collect();
        self.joined(arms)
    }

    fn bind(
        &mut self,
        pattern: &'w TypedPattern,
        (matched, held): (&Type, &Holdings),
        at: PointId,
    ) {
        if held.is_empty() || !self.binds_a_borrow(pattern) {
            let nothing = Holdings::default();
            for binder in pattern.binders() {
                self.builder.define(at, binder, &nothing);
            }
            return;
        }
        for (binder, links) in PatternLinks::new(self.rules.fields().parts()).of(pattern, matched) {
            let kept = self.rules.kept_borrows();
            let bound = if kept.part_keeps_every_borrow(&binder.ty, matched) {
                held.clone().moved(&links)
            } else {
                Holdings::default()
            };
            self.builder.define(at, binder, &bound);
        }
    }

    fn binds_a_borrow(&self, pattern: &TypedPattern) -> bool {
        let holding = self.rules.borrow_holding_types();
        (pattern.binders().into_iter()).any(|binder| holding.include(&binder.ty))
    }

    fn moved_by(&self, arm: &'w TypedArm, scrutinee: &'w TypedExpr) -> Option<LoanPlace> {
        let takes_a_value = arm
            .pattern
            .binders()
            .into_iter()
            .any(|binder| self.rules.moves(&binder.ty));
        LoanPlace::of(scrutinee).filter(|_| takes_a_value)
    }

    fn joined(&mut self, branches: impl IntoIterator<Item = Walked>) -> Walked {
        let (ends, held): (Vec<PointId>, Vec<Holdings>) = branches
            .into_iter()
            .map(|branch| (branch.end, branch.held))
            .unzip();
        let joined = self.builder.join(&ends);
        Walked::holding(
            joined,
            held.into_iter().fold(Holdings::default(), Holdings::merged),
        )
    }

    fn lend_after(&mut self, read: Walked, lending: Lending) -> Walked {
        let point = self.builder.join(&[read.end]);
        let lent = self.builder.lender(point).lend(lending);
        Walked::holding(point, read.held.merged(lent))
    }
}

impl<'w> LambdaBodies<'w> for BodyWalk<'w> {
    fn rules(&self) -> &'w LoanRules<'w> {
        self.rules
    }

    fn facts(&self, lambda: &'w TypedLambda) -> BodyFacts<'w> {
        Self {
            held_by_a_lost_borrow: LostBorrows::held_within(
                lambda,
                self.held_by_a_lost_borrow.clone(),
            ),
            ..Self::new(self.rules)
        }
        .walk(lambda)
    }
}

impl<'w> ExpressionWalk<'w> for BodyWalk<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        let walked = self.expr_holding(expr, at);
        if self.rules.borrow_holding_types().include(&expr.ty) {
            walked.beneath(self.rules.kept_borrows().layers_coerced_away(expr))
        } else {
            Walked::at(walked.end)
        }
    }

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        block
            .items
            .iter()
            .fold(Walked::at(at), |walked, item| match item {
                TypedBodyItem::Let(binder, value) => {
                    let read = self.expr(value, walked.end);
                    let bound = self.moved_after(read, value);
                    self.builder.define(bound.end, binder, &bound.held);
                    Walked::at(bound.end)
                }
                TypedBodyItem::Expr(value) => self.expr(value, walked.end),
            })
    }

    fn builder(&mut self) -> &mut BodyBuilder<'w> {
        &mut self.builder
    }

    fn held_by_a_lost_borrow(&self) -> &Holdings {
        &self.held_by_a_lost_borrow
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::loans::loan_source::LoanSource;

    struct WalkFixture;

    impl WalkFixture {
        fn change_of_v_in(body: &str) -> String {
            let text = format!("(defn main ()\n  (local v (vec 1 2))\n{body})");
            LoanSource::new(&text).line_of("change `v`")
        }
    }

    #[test]
    fn a_copy_out_of_a_borrow_passes_no_loan_to_the_call() {
        let line = WalkFixture::change_of_v_in("  (push! v (at v 0))");
        assert!(line.ends_with("no live loan"), "{line}");
    }

    #[test]
    fn a_borrow_argument_is_live_at_the_call_that_changes_its_place() {
        let source = LoanSource::new(
            "(defstruct car :make string :year i64)\n\n(defn relabel! (c m) (set! (:make c) (str m)))\n\n(defn main ()\n  (local c (->car :make (str \"a\") :year 1))\n  (relabel! c (:make c)))",
        );
        assert!(
            source
                .line_of("change `c`:")
                .ends_with("`c.make` lent at 7:15, passed to the call")
        );
        assert!(source.line_of("change `c.make`").ends_with("no live loan"));
    }

    #[test]
    fn a_loan_held_before_a_loop_is_live_at_a_change_inside_it() {
        let line = WalkFixture::change_of_v_in(
            "  (local e (at v 0))\n  (loop (i 0) (if (< i 2) (do (push! v 1) (recur (+ i 1))) (do)))\n  (println e)",
        );
        assert!(line.ends_with("held by `e`"), "{line}");
    }

    #[test]
    fn a_loan_used_only_before_the_change_is_not_live_there() {
        let line =
            WalkFixture::change_of_v_in("  (local r (at v 0))\n  (println r)\n  (push! v 4)");
        assert!(line.ends_with("no live loan"), "{line}");
    }

    #[test]
    fn a_local_that_takes_a_borrowed_place_moves_it() {
        let source = LoanSource::new(
            "(defn main ()\n  (local v (vec 1 2))\n  (local held (at v 0))\n  (local moved v)\n  (println held (len moved)))",
        );
        assert_eq!(
            source.line_of("move `v`"),
            "4:16 move `v`: `v` lent at 3:19, held by `held`"
        );
    }

    #[test]
    fn a_borrow_on_one_branch_reaches_the_result_from_both() {
        let source = LoanSource::new(
            "(defn pick! (v)\n  (local r (at v 0))\n  (if (> r 0) r (do (push! v 1) (at v 0))))\n\n(defn main ()\n  (local v (vec 1))\n  (println (pick! v)))",
        );
        assert!(
            source
                .line_of("3:28 change")
                .ends_with("lent at 2:16, returned")
        );
    }

    #[test]
    fn a_value_copied_out_of_a_borrow_holds_no_loan() {
        let line = WalkFixture::change_of_v_in(
            "  (local r (at v 0))\n  (local n (deref r))\n  (push! v 4)\n  (println n)",
        );
        assert!(line.ends_with("no live loan"), "{line}");
    }

    #[test]
    fn an_index_read_through_a_borrow_still_lends_the_vector() {
        let line = WalkFixture::change_of_v_in(
            "  (local w (vec 0))\n  (local x (at w 0))\n  (local r (at v x))\n  (push! v 4)\n  (println r)",
        );
        assert!(line.ends_with("held by `r`"), "{line}");
    }

    #[test]
    fn a_map_lookup_holds_the_map_and_not_the_key() {
        let source = LoanSource::new(
            "(defn main ()\n  (local m (hash-map (str \"k\") 1))\n  (local k (str \"k\"))\n  (local r (get m k))\n  (set! k (str \"j\"))\n  (set! m (hash-map (str \"j\") 2))\n  (println (unwrap r) k))",
        );
        assert!(!source.line_of("5:9 change").contains("`k` lent"));
        assert!(
            source
                .line_of("6:9 change")
                .contains("`m` lent at 4:17, held by `r`")
        );
    }

    #[test]
    fn a_borrowed_key_s_own_loans_stay_out_of_a_map_lookup() {
        let source = LoanSource::new(
            "(defn main ()\n  (local m (hash-map (str \"k\") 1))\n  (local k (str \"k\"))\n  (local key (as-str k))\n  (local r (get m key))\n  (set! k (str \"j\"))\n  (println (unwrap r)))",
        );
        let line = source.line_of("change `k`");
        assert!(
            line.split("; ")
                .all(|loan| !(loan.contains("`k` lent") && loan.ends_with("held by `r`"))),
            "{line}"
        );
    }

    #[test]
    fn a_prelude_call_with_two_borrowed_parameters_holds_both_loans() {
        let line = WalkFixture::change_of_v_in(
            "  (local d 0)\n  (local e (unwrap-or (first v) (ref d)))\n  (push! v 4)\n  (println e)",
        );
        assert!(line.contains("`v` lent at 4:30, held by `e`"), "{line}");
        assert!(line.contains("`d` lent at 4:38, held by `e`"), "{line}");
    }

    #[test]
    fn a_borrow_taken_through_a_borrowed_local_keeps_the_loan_it_holds() {
        let line = WalkFixture::change_of_v_in(
            "  (local r (ref v))\n  (local e (at r 0))\n  (push! v 4)\n  (println e)",
        );
        assert!(line.contains("`v` lent at 3:17, held by `e`"), "{line}");
    }

    #[test]
    fn a_helper_result_borrowed_from_a_written_borrowed_parameter_holds_its_loan() {
        let source = LoanSource::new(
            "(defn head ((v (ref (vec i64)))) (at v 0))\n\n(defn main ()\n  (local v (vec 1 2))\n  (local r (head (ref v)))\n  (push! v 4)\n  (println r))",
        );
        let line = source.line_of("6:10 change");
        assert!(line.ends_with("`v` lent at 5:23, held by `r`"), "{line}");
    }

    #[test]
    fn a_borrow_read_only_through_a_copy_stays_live_until_that_read() {
        let line = WalkFixture::change_of_v_in(
            "  (local r (at v 0))\n  (push! v 4)\n  (println (+ (deref r) 1))",
        );
        assert!(line.ends_with("`v` lent at 3:16, held by `r`"), "{line}");
    }

    #[test]
    fn a_written_ref_lends_its_place() {
        let line =
            WalkFixture::change_of_v_in("  (local r (ref v))\n  (push! v 4)\n  (println (len r))");
        assert!(line.ends_with("`v` lent at 3:17, held by `r`"), "{line}");
    }

    #[test]
    fn a_struct_holds_the_loans_of_every_field_and_an_update_and_a_variant_hold_theirs() {
        let source = LoanSource::new(
            "(defstruct both :a (ref i64) :b (ref i64))\n\n(defn main ()\n  (local v (vec 1 2))\n  (local w (vec 3))\n  (local p (->both :a (at v 0) :b (at w 0)))\n  (local q (assoc p :b (at v 1)))\n  (local o (some (at w 0)))\n  (push! v 4)\n  (println (:a p) (:b q) (unwrap-or o (at v 0))))",
        );
        let line = source.line_of("change `v`");
        assert!(line.contains("`v` lent at 6:27, held by `p`"), "{line}");
        assert!(line.contains("`v` lent at 7:28, held by `q`"), "{line}");
        assert!(line.contains("`w` lent at 8:22, held by `o`"), "{line}");
    }

    #[test]
    fn a_match_binder_holds_the_loans_of_the_matched_value() {
        let line = WalkFixture::change_of_v_in(
            "  (match (first v)\n    ((some x) (do (push! v 1) (println x)))\n    (none (println 0)))",
        );
        assert!(line.ends_with("`v` lent at 3:17, held by `x`"), "{line}");
    }

    #[test]
    fn a_field_read_through_a_value_holding_a_borrow_keeps_that_borrow() {
        let source = LoanSource::new(
            "(defstruct tag :label (ref string))\n\n(defn main ()\n  (local v (vec (str \"a\")))\n  (local t (->tag :label (at v 0)))\n  (local l (:label t))\n  (push! v (str \"b\"))\n  (println l))",
        );
        assert!(
            source
                .line_of("change `v`")
                .contains("`v` lent at 5:30, held by `l`")
        );
    }

    #[test]
    fn an_update_moves_its_collection_before_it_reads_the_item() {
        let source = LoanSource::new(
            "(defn main ()\n  (local v (vec 1 2))\n  (local held (at v 0))\n  (local updated (assoc v 1 (deref held)))\n  (println (at updated 1)))",
        );
        assert_eq!(
            source.line_of("move `v`"),
            "4:25 move `v`: `v` lent at 3:19, held by `held`"
        );
    }

    #[test]
    fn a_borrowed_place_moved_into_a_call_is_a_move() {
        let source = LoanSource::new(
            "(defn keep (xs) xs)\n\n(defn main ()\n  (local v (vec 1 2))\n  (local r (at v 0))\n  (local k (keep v))\n  (println r (len k)))",
        );
        assert_eq!(
            source.line_of("move `v`"),
            "6:18 move `v`: `v` lent at 5:16, held by `r`"
        );
    }

    #[test]
    fn a_local_moved_into_another_is_not_live_at_its_own_move() {
        let source = LoanSource::new(
            "(defstruct tag :label (ref string) :note string)\n\n(defn main ()\n  (local v (vec (str \"a\")))\n  (local t (->tag :label (at v 0) :note (str \"n\")))\n  (local u t)\n  (println (:label u)))",
        );
        assert!(source.line_of("move `t`").ends_with("no live loan"));
    }

    #[test]
    fn a_written_mut_lends_its_place_mutably() {
        let source = LoanSource::new(
            "(defn main ()\n  (local v (vec 1 2))\n  (local m (mut v))\n  (push! m 3)\n  (println (len v)))",
        );
        assert_eq!(source.line_of("3:17"), "3:17 change `v`: no live loan");
        assert!(
            source
                .line_of("4:10")
                .contains("mut `v` lent at 3:17, held by `m`")
        );
    }

    #[test]
    fn a_borrow_of_a_call_result_keeps_the_call_s_loans() {
        let line = WalkFixture::change_of_v_in(
            "  (local o (ref (first v)))\n  (push! v 3)\n  (println (unwrap (deref o)))",
        );
        assert!(line.ends_with("held by `o`"), "{line}");
    }

    #[test]
    fn a_template_with_one_borrowed_parameter_lends_it() {
        let source = LoanSource::new(
            "(defn main ()\n  (local s (str \"abc\"))\n  (local t (subs (as-str s) 0 1))\n  (set! s (str \"x\"))\n  (println t))",
        );
        assert!(
            source
                .line_of("change `s`")
                .ends_with("`s` lent at 3:26, held by `t`")
        );
    }

    #[test]
    fn a_copy_struct_read_from_a_field_keeps_its_borrow() {
        let source = LoanSource::new(
            "(defstruct tag :label (ref string))\n(defstruct holder :tag tag)\n\n(defn main ()\n  (local v (vec (str \"a\")))\n  (local b (->holder :tag (->tag :label (at v 0))))\n  (local t (:tag b))\n  (push! v (str \"b\"))\n  (println (:label t)))",
        );
        assert!(source.line_of("change `v`").ends_with("held by `t`"));
    }

    #[test]
    fn a_match_that_binds_only_copies_moves_nothing() {
        let source = LoanSource::new(
            "(defenum entry (pair string i64) empty)\n\n(defn main ()\n  (local e (entry/pair (str \"a\") 1))\n  (local r (ref e))\n  (match e\n    ((entry/pair _ n) (println n))\n    (entry/empty (println 0)))\n  (match r ((entry/pair s _) (println s)) (entry/empty (println 1))))",
        );
        assert!(!source.report().contains("move `e`"), "{}", source.report());
    }

    #[test]
    fn a_split_holds_the_loans_of_the_text_and_the_pattern() {
        let source = LoanSource::new(
            "(defn main ()\n  (local s (str \"a,b\"))\n  (local p (str \",\"))\n  (local it (split (as-str s) (as-str p)))\n  (set! p (str \";\"))\n  (println (count it)))",
        );
        let line = source.line_of("change `p`");
        assert!(line.contains("`p` lent at 4:39, held by `it`"), "{line}");
        assert!(line.contains("`s` lent at 4:28, held by `it`"), "{line}");
    }

    #[test]
    fn a_popped_value_holds_what_the_vector_held_and_not_the_vector() {
        let source = LoanSource::new(
            "(defn main ()\n  (local s (str \"a\"))\n  (local v (vec (as-str s)))\n  (local x (pop! v))\n  (push! v (as-str s))\n  (println (unwrap x) (len v)))",
        );
        assert!(!source.line_of("5:10 change").contains("mut `v`"));
    }

    #[test]
    fn a_helper_result_holds_the_loan_of_the_argument_it_borrows_from() {
        let source = LoanSource::new(
            "(defn first-of (v) (at v 0))\n\n(defn main ()\n  (local v (vec 1 2))\n  (local r (first-of v))\n  (push! v 4)\n  (println r))",
        );
        let line = source.line_of("6:10 change");
        assert!(line.ends_with("`v` lent at 5:22, held by `r`"), "{line}");
    }

    #[test]
    fn a_helper_result_that_borrows_no_parameter_holds_no_loan() {
        let source = LoanSource::new(
            "(defn size-of (v) (len v))\n\n(defn main ()\n  (local v (vec 1 2))\n  (local n (size-of v))\n  (push! v 4)\n  (println n))",
        );
        assert!(source.line_of("6:10 change").ends_with("no live loan"));
    }
}
