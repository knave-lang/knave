use super::access::CopiedRead;
use super::body_builder::BodyBuilder;
use super::body_facts::BodyFacts;
use super::borrow_walk::BorrowWalk;
use super::call_site::CallSite;
use super::call_walk::CallWalk;
use super::closure::Closure;
use super::closure_captures::ClosureCaptures;
use super::expression_walk::ExpressionWalk;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::loop_walk::LoopWalk;
use super::moved_part::MovedPart;
use super::opaque_results::OpaqueResults;
use super::path_end::PathEnd;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::repeated_function::RepeatedFunction;
use super::scope_walk::ScopeWalk;
use super::struct_update::StructUpdate;
use super::value_target::ValueTarget;
use super::walked::Walked;
use crate::types::{
    PassedCall, TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedStructExpr,
};

pub struct BodyWalk<'w> {
    rules: &'w LoanRules<'w>,
    builder: BodyBuilder<'w>,
    closures: Vec<Closure<'w>>,
    opaque_results: OpaqueResults,
    repeated: Option<RepeatedFunction<'w>>,
}

impl<'w> BodyWalk<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self {
            rules,
            builder: BodyBuilder::from(rules),
            closures: Vec::new(),
            opaque_results: OpaqueResults::default(),
            repeated: None,
        }
    }

    pub fn repeating(self, function: RepeatedFunction<'w>) -> Self {
        Self {
            repeated: Some(function),
            ..self
        }
    }

    pub fn walk(mut self, lambda: &'w TypedLambda) -> BodyFacts<'w> {
        (self.builder.closures().copied).bind_parameters(&lambda.params);
        let tail = self.block(&lambda.body, ValueTarget::Value, PointId::ENTRY);
        self.builder
            .into_facts(tail.held, self.closures, self.opaque_results)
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
        self.builder
            .into_facts(beside, self.closures, self.opaque_results)
    }

    fn read_without_moving_for(
        &mut self,
        target: ValueTarget<'w>,
        expr: &'w TypedExpr,
        at: PointId,
    ) -> Walked {
        let walked = self.walk_without_access_for(target, expr, at);
        if self.builder.operands().loans().lends_as_mut()
            && let Some(place) = self.copied_place(expr)
        {
            let copying = PlaceAccess::new(place, &CopiedRead, expr.span);
            self.builder.lender(walked.end).access(copying);
        }
        walked
    }

    fn walk_without_access_for(
        &mut self,
        target: ValueTarget<'w>,
        expr: &'w TypedExpr,
        at: PointId,
    ) -> Walked {
        let walked = self.evaluate(target, expr, at);
        if (self.rules.value_uses().called_templates()).never_return_from(expr) {
            return PathEnd::new(&mut self.builder, walked.end).leave_the_body();
        }
        if walked.holds_nothing() || !self.rules.borrow_holding_types().include(&expr.ty) {
            Walked::at(walked.end)
        } else {
            walked.beneath(self.rules.kept_borrows().layers_coerced_away(expr))
        }
    }

    fn evaluate(&mut self, target: ValueTarget<'w>, expr: &'w TypedExpr, at: PointId) -> Walked {
        match &expr.kind {
            TypedExprKind::Leaf(_) | TypedExprKind::Fn(_) => self.value(expr, at),
            TypedExprKind::Borrow(kind, inner) => BorrowWalk::new(self).borrowed(*kind, inner, at),
            TypedExprKind::Deref(reference) => BorrowWalk::new(self).dereferenced(reference, at),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                BorrowWalk::new(self).field_read(expr, owner, at)
            }
            _ => self.computed(target, expr, at),
        }
    }

    fn computed(&mut self, target: ValueTarget<'w>, expr: &'w TypedExpr, at: PointId) -> Walked {
        match &expr.kind {
            _ if let Some(call) = PassedCall::of(expr) => self.call(target, &call, at),
            _ if let Some(update) = StructUpdate::of(expr) => self.struct_updated(&update, at),
            TypedExprKind::Recur(arguments) => LoopWalk::new(self).recur(arguments, at),
            TypedExprKind::Control(control) => self.control(target, control, at),
            TypedExprKind::Assoc(collection, path, item) => {
                let written = path.keys().chain(std::iter::once(item.as_ref()));
                self.updated(collection, written, at)
            }
            _ => self.sequence(expr.children().into_iter(), at),
        }
    }

    fn struct_updated(&mut self, update: &StructUpdate<'w>, at: PointId) -> Walked {
        let read = self.read_without_moving(update.base(), at);
        let written = self.sequence(update.written(), read.end);
        for moved in update.moved_fields(self.rules.type_moves()) {
            self.builder.lender(written.end).move_part_out(moved);
        }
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
        let taken = self.take(collection, at);
        let written = self.sequence(written, taken.end);
        Walked::holding(written.end, taken.held.merged(written.held))
    }

    fn value(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                let point = self.builder.join(&[at]);
                (self.builder.operands()).use_value(point, *binding, expr.span);
                Walked::holding(point, Holdings::from(HeldValue::of(*binding)))
            }
            TypedExprKind::Fn(lambda) => {
                self.closures.push(Closure::new(lambda, expr.span));
                ClosureCaptures::of(lambda, self.rules).lend_at(&mut self.builder, at)
            }
            _ => Walked::at(at),
        }
    }

    fn call(&mut self, target: ValueTarget<'w>, call: &PassedCall<'w>, at: PointId) -> Walked {
        let site = CallSite::new(call.callee, call.arguments, self.rules());
        if let Some(lambda) = site.repeated_lambda() {
            return (LoopWalk::new(self).giving_to(target)).repeated(lambda, site.arguments(), at);
        }
        let next_pass = (self.repeated.as_ref())
            .and_then(|function| function.next_pass(call.callee, call.arguments));
        CallWalk::new(self, site).before(next_pass).walk(at)
    }

    fn copied_place(&self, expr: &TypedExpr) -> Option<LoanPlace> {
        LoanPlace::of(expr)
            .filter(|_| !expr.ty.is_reference() && !self.rules.type_moves().moves(&expr.ty))
    }

    fn sequence(&mut self, values: impl Iterator<Item = &'w TypedExpr>, at: PointId) -> Walked {
        values.fold(Walked::at(at), |walked, value| {
            let first = self.builder.operands().next_point();
            let next = self.take(value, walked.end);
            self.builder
                .operands()
                .keep_closures_since(first, &walked.held);
            Walked::holding(next.end, walked.held.merged(next.held))
        })
    }

    fn control(
        &mut self,
        target: ValueTarget<'w>,
        control: &'w TypedControl,
        at: PointId,
    ) -> Walked {
        match control {
            TypedControl::Block(block) => {
                (ScopeWalk::new(self).giving_to(target)).inner_block(block, at)
            }
            TypedControl::If(condition, then, otherwise) => {
                let decided = self.take(condition, at);
                let branches = [
                    self.take_for(target, then, decided.end),
                    self.take_for(target, otherwise, decided.end),
                ];
                self.joined(branches)
            }
            TypedControl::Match(matched) => {
                let arms = ScopeWalk::new(self).giving_to(target).arms(matched, at);
                self.joined(arms)
            }
        }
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
}

impl<'w> ExpressionWalk<'w> for BodyWalk<'w> {
    fn take(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        self.take_for(ValueTarget::Value, expr, at)
    }

    fn take_for(&mut self, target: ValueTarget<'w>, expr: &'w TypedExpr, at: PointId) -> Walked {
        let read = self.read_without_moving_for(target, expr, at);
        let Some(moved) = MovedPart::of(expr, self.rules.type_moves()) else {
            return read;
        };
        let point = self.builder.join(&[read.end]);
        self.builder.lender(point).move_out(moved);
        Walked::holding(point, read.held)
    }

    fn read_without_moving(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        self.read_without_moving_for(ValueTarget::Value, expr, at)
    }

    fn walk_without_access(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        self.walk_without_access_for(ValueTarget::Value, expr, at)
    }

    fn block(&mut self, block: &'w TypedBlock, target: ValueTarget<'w>, at: PointId) -> Walked {
        ScopeWalk::new(self).giving_to(target).body(block, at)
    }

    fn rules(&self) -> &'w LoanRules<'w> {
        self.rules
    }

    fn builder(&mut self) -> &mut BodyBuilder<'w> {
        &mut self.builder
    }

    fn opaque_results(&mut self) -> &mut OpaqueResults {
        &mut self.opaque_results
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
