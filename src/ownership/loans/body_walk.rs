use super::body_builder::BodyBuilder;
use super::body_facts::BodyFacts;
use super::bound_closures::BoundClosures;
use super::call_site::CallSite;
use super::call_walk::CallWalk;
use super::closure::Closure;
use super::closure_captures::ClosureCaptures;
use super::expression_walk::ExpressionWalk;
use super::followed_calls::FollowedCalls;
use super::function_reads::FunctionReads;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::item_callback::ItemCallback;
use super::item_reads::ItemReads;
use super::known_closure::KnownClosure;
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::loop_walk::LoopWalk;
use super::part_walk::PartWalk;
use super::pattern_binders::PatternBinders;
use super::point_id::PointId;
use super::stored_references::StoredReferences;
use super::walked::Walked;
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::{
    PassedCall, TypedArm, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedMatch, TypedStructExpr,
};

pub struct BodyWalk<'w> {
    rules: &'w LoanRules<'w>,
    builder: BodyBuilder<'w>,
    closures: Vec<Closure<'w>>,
    bound_closures: BoundClosures<'w>,
    followed_calls: Option<FollowedCalls>,
}

impl<'w> BodyWalk<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self {
            rules,
            builder: BodyBuilder::from(rules.shapes()),
            closures: Vec::new(),
            bound_closures: BoundClosures::default(),
            followed_calls: None,
        }
    }

    pub fn walk(mut self, lambda: &'w TypedLambda) -> BodyFacts<'w> {
        let tail = self.block(&lambda.body, PointId::ENTRY);
        self.builder.into_facts(tail.held, self.closures)
    }

    fn expr_holding(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        match &expr.kind {
            TypedExprKind::Leaf(_) | TypedExprKind::Fn(_) => self.value(expr, at),
            TypedExprKind::Borrow(kind, inner) => self.borrowed(*kind, inner, at),
            TypedExprKind::Deref(_) => self.dereferenced(expr, at),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                self.field_read(expr, owner, at)
            }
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
            TypedExprKind::Assoc(collection, keys, item) => {
                let written = keys.iter().chain(std::iter::once(item.as_ref()));
                self.updated(collection, written, at)
            }
            TypedExprKind::Struct(TypedStructExpr::New(owner, fields)) => {
                PartWalk::new(self).fields(*owner, fields, at)
            }
            TypedExprKind::Struct(TypedStructExpr::Update(owner, base, fields)) => {
                let read = self.expr(base, at);
                let left = PartWalk::new(self).left_by_update(&base.ty, fields, read.held);
                let stored = PartWalk::new(self).fields(*owner, fields, read.end);
                Walked::holding(stored.end, left.merged(stored.held))
            }
            TypedExprKind::Variant(variant, payload, _) => {
                PartWalk::new(self).payload(*variant, payload, at)
            }
            _ => self.sequence(expr.children().into_iter(), at),
        }
    }

    fn updated(
        &mut self,
        collection: &'w TypedExpr,
        written: impl Iterator<Item = &'w TypedExpr>,
        at: PointId,
    ) -> Walked {
        let read = self.expr(collection, at);
        let moved = self.moved_after(read, collection);
        let written = self.sequence(written, moved.end);
        Walked::holding(written.end, moved.held.merged(written.held))
    }

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        let point = self.builder.join(&[read.end]);
        if let Some(place) = LoanPlace::of(value).filter(|_| self.rules.moves(&value.ty)) {
            self.builder.lender(point).move_out(place, value.span);
        }
        Walked::holding(point, read.held)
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
        if let Some(lambda) = site.repeated_lambda() {
            return LoopWalk::new(self).repeated(lambda, site.arguments(), at);
        }
        let followed = self
            .followed_calls
            .as_mut()
            .map(|calls| calls.follow(site.callee(), &self.bound_closures))
            .unwrap_or_default();
        if followed.is_empty() {
            return CallWalk::new(self, site).walk(at);
        }
        let results: Vec<Walked> = followed
            .into_iter()
            .map(|closure| LoopWalk::new(self).called(closure, site.arguments(), at))
            .collect();
        self.joined(results)
    }

    fn borrowed(&mut self, kind: ReferenceKind, inner: &'w TypedExpr, at: PointId) -> Walked {
        match LoanPlace::of(inner) {
            Some(place) => {
                let read = self.place_root(inner, at);
                let lending = Lending::new(place, <dyn LoanKind>::of(kind), inner.span);
                self.lend_after(read, lending)
            }
            None => {
                let read = self.expr(inner, at);
                let lender = self.builder.lender(read.end);
                read.lent_as_temporary(inner, lender)
            }
        }
    }

    fn dereferenced(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        let read = self.sequence(expr.children().into_iter(), at);
        Walked::holding(read.end, read.held.referent())
    }

    fn field_read(&mut self, expr: &'w TypedExpr, owner: &'w TypedExpr, at: PointId) -> Walked {
        let Some(place) = LoanPlace::of(expr) else {
            return self.temporary_field_read(expr, owner, at);
        };
        let root = StoredReferences::path_root(owner);
        let read = self.expr(root, at);
        let held = PartWalk::new(self).read_along(expr, read.held);
        let read = Walked::holding(read.end, held);
        if !expr.ty.is_reference() {
            return read.copied_out_of(root);
        }
        if self.rules.stored_references().lie_on(expr) {
            return self.read_after(read.copied_out_of(root), place, expr.span);
        }
        if root.ty.is_reference() {
            return self.read_after(read, place, expr.span);
        }
        let shared = <dyn LoanKind>::of(ReferenceKind::Shared);
        self.lend_after(read, Lending::new(place, shared, expr.span))
    }

    fn temporary_field_read(
        &mut self,
        expr: &'w TypedExpr,
        owner: &'w TypedExpr,
        at: PointId,
    ) -> Walked {
        let read = self.expr(owner, at);
        let held = PartWalk::new(self).read(expr, read.held);
        let read = Walked::holding(read.end, held);
        if !expr.ty.is_reference() || self.rules.stored_references().are_read_by(expr) {
            return read.copied_out_of(owner);
        }
        if owner.ty.is_reference() || self.rules.stored_references().lie_on(owner) {
            return read;
        }
        let lender = self.builder.lender(read.end);
        read.lent_as_temporary(expr, lender)
    }

    fn closure_reads(&self, closure: KnownClosure<'w>) -> ItemReads {
        let lambda = closure.lambda;
        let result = lambda.body.tail().map(|tail| &tail.ty);
        if !result.is_some_and(|result| self.rules.holds_a_borrow(result)) {
            return ItemReads::default();
        }
        let mut walk = Self {
            bound_closures: self.bound_closures.clone(),
            followed_calls: Some(FollowedCalls::default()),
            ..Self::new(self.rules)
        };
        let probes = ItemReads::probes(&mut walk.builder.lender(PointId::ENTRY));
        for parameter in &lambda.params {
            let changes = walk.builder.changes();
            let item = closure
                .parameters
                .received(probes.clone(), parameter, changes);
            walk.builder.define(PointId::ENTRY, parameter, &item);
        }
        let coerced_layers = ItemCallback::new(lambda).coerced_layers();
        let kept = closure.kept_whole(self.rules.result_ties());
        let returned = walk.block(&lambda.body, PointId::ENTRY).held.merged(kept);
        let calls = walk.followed_calls.take().unwrap_or_default();
        let facts = walk.builder.into_facts(returned, walk.closures);
        ItemReads::of_probes(&facts, &calls).beneath(coerced_layers)
    }

    fn read_after(&mut self, read: Walked, place: LoanPlace, span: Span) -> Walked {
        let point = self.builder.join(&[read.end]);
        self.builder.lender(point).read(place, span);
        Walked::holding(point, read.held)
    }

    fn sequence(&mut self, values: impl Iterator<Item = &'w TypedExpr>, at: PointId) -> Walked {
        values.fold(Walked::at(at), |walked, value| {
            let next = self.expr(value, walked.end);
            Walked::holding(next.end, walked.held.merged(next.held))
        })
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
                let binders = PatternBinders::new(self.builder.changes());
                for (binder, held) in binders.holding(&arm.pattern, &value.held) {
                    self.builder.define(bound, binder, &held);
                }
                self.block(&arm.body, bound)
            })
            .collect();
        self.joined(arms)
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
        Walked::holding(point, read.held.within().merged(lent))
    }
}

impl<'w> ExpressionWalk<'w> for BodyWalk<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        if let Some(calls) = &mut self.followed_calls {
            calls.note(expr);
        }
        let walked = self.expr_holding(expr, at);
        if self.rules.holds_a_borrow(&expr.ty) {
            walked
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
                    self.bound_closures.bind(binder.binding, value);
                    Walked::at(bound.end)
                }
                TypedBodyItem::Expr(value) => self.expr(value, walked.end),
            })
    }

    fn rules(&self) -> &'w LoanRules<'w> {
        self.rules
    }

    fn builder(&mut self) -> &mut BodyBuilder<'w> {
        &mut self.builder
    }

    fn item_reads(&self, callback: &'w TypedExpr) -> ItemReads {
        match self.bound_closures.closures_of(callback) {
            Some(closures) => closures
                .into_iter()
                .map(|closure| self.closure_reads(closure))
                .fold(ItemReads::default(), ItemReads::merged),
            None => FunctionReads::new(self.rules).of(callback),
        }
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
