use rustc_hash::FxHashSet;

use super::argument_stores::{ArgumentStore, ArgumentStores};
use super::block_walk::BlockWalk;
use super::body_builder::BodyBuilder;
use super::body_facts::BodyFacts;
use super::call_site::CallSite;
use super::call_walk::CallWalk;
use super::closure::Closure;
use super::closure_captures::ClosureCaptures;
use super::coerced_results::CoercedResults;
use super::control_walk::ControlWalk;
use super::drop_scopes::{DropScopes, ScopeForm};
use super::expression_walk::ExpressionWalk;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::lending::Lending;
use super::lent_extent::LentExtent;
use super::lent_temporary::LentTemporary;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::loop_walk::LoopWalk;
use super::moved_value::MovedValue;
use super::next_turn::NextTurn;
use super::point_id::PointId;
use super::struct_update::StructUpdate;
use super::walked::Walked;
use crate::core::{BindingId, ReferenceKind};
use crate::source::Span;
use crate::types::{
    PassedCall, TypedBlock, TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedStructExpr,
};

pub struct BodyWalk<'w> {
    rules: &'w LoanRules<'w>,
    builder: BodyBuilder<'w>,
    closures: Vec<Closure<'w>>,
    next_turn: Option<NextTurn<'w>>,
    coerced: CoercedResults,
}

impl<'w> BodyWalk<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self {
            rules,
            builder: BodyBuilder::default(),
            closures: Vec::new(),
            next_turn: None,
            coerced: CoercedResults::default(),
        }
    }

    pub fn keeping(self, kept: FxHashSet<BindingId>) -> Self {
        Self {
            builder: BodyBuilder::from(DropScopes::keeping(kept)),
            ..self
        }
    }

    pub fn walk_function(
        self,
        definition: &TypedDefinition,
        lambda: &'w TypedLambda,
    ) -> BodyFacts<'w> {
        Self {
            next_turn: Some(NextTurn::of(definition, lambda)),
            ..self
        }
        .walk(lambda)
    }

    pub fn walk(mut self, lambda: &'w TypedLambda) -> BodyFacts<'w> {
        let form = ScopeForm::of_block(&lambda.body, self.rules);
        self.builder.scopes().enter(form);
        let tail = BlockWalk::new(&mut self).items(&lambda.body, PointId::ENTRY);
        self.builder.into_facts(tail.held, self.closures)
    }

    pub fn walk_beside(mut self, call: PassedCall<'w>, closure: usize) -> BodyFacts<'w> {
        let site = CallSite::new(call.callee, call.arguments, self.rules);
        let (_, passed) = CallWalk::new(&mut self, site).passed(PointId::ENTRY);
        let beside = passed
            .iter()
            .enumerate()
            .filter(|(position, _)| *position != closure)
            .map(|(_, passed)| passed.all())
            .fold(Holdings::default(), Holdings::merged);
        self.builder.into_facts(beside, self.closures)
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
            TypedExprKind::Assign(assignment) => {
                let call = PassedCall {
                    callee: &assignment.template,
                    arguments: &assignment.arguments,
                };
                self.storing_call(call, ArgumentStores::of_assignment(assignment), at)
            }
            _ if let Some(call) = PassedCall::of(expr) => {
                let stores = self.rules.drops().arguments().stores_of(call);
                self.storing_call(call, stores, at)
            }
            _ if let Some(update) = StructUpdate::of(expr) => self.struct_updated(&update, at),
            TypedExprKind::Recur(arguments) => LoopWalk::new(self).recur(arguments, at),
            TypedExprKind::Control(control) => ControlWalk::new(self).walk(control, at),
            TypedExprKind::Assoc(collection, path, item) => {
                let written = path.keys().chain(std::iter::once(item.as_ref()));
                self.updated(collection, written, at)
            }
            _ => self.sequence(expr.children().into_iter(), at),
        }
    }

    fn struct_updated(&mut self, update: &StructUpdate<'w>, at: PointId) -> Walked {
        let read = self.expr(update.base(), at);
        let written = self.sequence(update.written(), read.end);
        if update.keeps_borrows_of_its_base(self.rules) {
            Walked::holding(written.end, read.held.merged(written.held))
        } else {
            written
        }
    }

    fn updated(
        &mut self,
        collection: &'w TypedExpr,
        written: impl Iterator<Item = &'w TypedExpr>,
        at: PointId,
    ) -> Walked {
        let read = self.expr(collection, at);
        let moved = MovedValue::new(collection).after(read, self);
        let written = self.sequence(written, moved.end);
        Walked::holding(written.end, moved.held.merged(written.held))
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

    fn storing_call(
        &mut self,
        call: PassedCall<'w>,
        stores: impl IntoIterator<Item = ArgumentStore>,
        at: PointId,
    ) -> Walked {
        let site = CallSite::new(call.callee, call.arguments, self.rules);
        let stores = stores.into_iter().collect();
        for coerced in self.rules.drops().arguments().coerced_by(call) {
            self.coerced.add(coerced);
        }
        match site.repeated_lambda() {
            Some(lambda) => LoopWalk::new(self).repeated(lambda, call.arguments, at),
            None => {
                let next_turn =
                    (self.next_turn.as_ref()).and_then(|next| next.values_from(call.arguments));
                CallWalk::new(self, site)
                    .storing(stores)
                    .starting(next_turn)
                    .walk(at)
            }
        }
    }

    fn borrowed(&mut self, kind: ReferenceKind, inner: &'w TypedExpr, at: PointId) -> Walked {
        let read = self.place_root(inner, at);
        let held = if self.rules.drops().places().are_lent_by(inner) {
            read.held
        } else {
            (self.rules().stored_references()).held_by_a_borrow_of(inner, read.held)
        };
        match self.lending(kind, inner) {
            Some(lending) => self.lend(Walked::holding(read.end, held), lending),
            None => self.lend_temporary(Walked::holding(read.end, held), inner),
        }
    }

    fn may_lift_temporaries(&self, expr: &TypedExpr) -> bool {
        matches!(
            expr.kind,
            TypedExprKind::Call(..) | TypedExprKind::Control(TypedControl::Block(_))
        ) && self.rules.borrow_holding_types().include(&expr.ty)
    }

    fn dereferenced(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        let read = self.sequence(expr.children().into_iter(), at);
        Walked::holding(read.end, read.held.referent())
    }

    fn field_read(&mut self, expr: &'w TypedExpr, owner: &'w TypedExpr, at: PointId) -> Walked {
        let root = self.expr(LoanPlace::owner_at_the_root(owner), at);
        let stored = self.rules().stored_references();
        let read = Walked::holding(root.end, stored.held_by(expr, root.held));
        if !expr.ty.is_reference() {
            return read;
        }
        if stored.are_read_through(expr) {
            return match LoanPlace::of(expr) {
                Some(place) => self.read_after(read, place, expr.span),
                None => read,
            };
        }
        match self.lending(ReferenceKind::Shared, expr) {
            Some(lending) => self.lend(Walked::holding(read.end, read.held.within()), lending),
            None => self.lend_temporary(read, owner),
        }
    }

    fn lending(&self, kind: ReferenceKind, lent: &TypedExpr) -> Option<Lending> {
        let extent = LentExtent::of(lent, &self.rules.stored_references());
        let lending = Lending::new(LoanPlace::of(lent)?, <dyn LoanKind>::of(kind), lent.span);
        Some(lending.over(extent))
    }

    fn lend_temporary(&mut self, read: Walked, borrowed: &'w TypedExpr) -> Walked {
        let Some(temporary) = LentTemporary::behind(borrowed) else {
            return read;
        };
        let point = self.builder.join(&[read.end]);
        let lent = temporary.lend(&mut self.builder, point);
        Walked::holding(point, read.held.merged(lent))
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

    fn lend(&mut self, read: Walked, lending: Lending) -> Walked {
        let point = self.builder.join(&[read.end]);
        let lent = self.builder.lender(point).lend(lending);
        Walked::holding(point, read.held.merged(lent))
    }
}

impl<'w> ExpressionWalk<'w> for BodyWalk<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        if self.may_lift_temporaries(expr)
            && let Some(note) = self.rules.drops().notes_of(expr)
        {
            self.builder.scopes().note(note);
        }
        let walked = self.expr_holding(expr, at);
        if walked.holds_nothing() {
            walked
        } else if self.rules.borrow_holding_types().include(&expr.ty) {
            walked
                .beneath(self.rules.traced().kept.layers_coerced_away(expr))
                .beneath(self.coerced.layers_dropped_from(expr))
        } else {
            Walked::at(walked.end)
        }
    }

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        BlockWalk::new(self).walk(block, at)
    }

    fn rules(&self) -> &'w LoanRules<'w> {
        self.rules
    }

    fn builder(&mut self) -> &mut BodyBuilder<'w> {
        &mut self.builder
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
