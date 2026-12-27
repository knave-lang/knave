use rustc_hash::FxHashMap;

use super::argument_context::ArgumentContext;
use super::mode_demands::ModeDemands;
use super::passing::{ParamMode, PassedCall};
use super::tail_recurrence::TailRecurrence;
use super::ty::Type;
use super::typed::{
    TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedMatch, TypedStructExpr,
};
use crate::core::{BindingId, FieldLabel, ReferenceKind};
use crate::source::Span;

pub struct ModeWalk<'d, D> {
    demands: &'d mut D,
    recurrence: TailRecurrence,
    pattern_modes: FxHashMap<BindingId, ParamMode>,
}

impl<'d, D: ModeDemands> ModeWalk<'d, D> {
    pub fn new(demands: &'d mut D, recurrence: TailRecurrence) -> Self {
        Self {
            demands,
            recurrence,
            pattern_modes: FxHashMap::default(),
        }
    }

    pub fn body(&mut self, body: &TypedBlock) {
        self.block(body, ParamMode::Own);
    }

    fn expr(&mut self, expr: &TypedExpr, context: ParamMode) {
        if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) {
            return self.call(callee, arguments);
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.require(*binding, context, expr.span)
            }
            TypedExprKind::Recur(arguments) => self.recur(arguments),
            TypedExprKind::Fn(lambda) => self.closure_body(lambda),
            TypedExprKind::Control(control) => self.control(control, context),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                let owner_context = self.owner_context(owner, &expr.ty, context);
                self.expr(owner, owner_context)
            }
            _ => self.value(expr),
        }
    }

    fn value(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Shared, place) | TypedExprKind::Deref(place) => {
                self.expr(place, ParamMode::Ref)
            }
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => {
                self.expr(place, ParamMode::Mut)
            }
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, fields)) => {
                self.updated(base, fields)
            }
            _ => self.moved(expr.children()),
        }
    }

    fn moved<'e>(&mut self, values: impl IntoIterator<Item = &'e TypedExpr>) {
        for value in values {
            self.expr(value, ParamMode::Own);
        }
    }

    fn closure_body(&mut self, lambda: &TypedLambda) {
        let outer = std::mem::take(&mut self.recurrence);
        self.body(&lambda.body);
        self.recurrence = outer;
    }

    fn updated(&mut self, base: &TypedExpr, fields: &[(FieldLabel, TypedExpr)]) {
        self.update_base(base);
        self.moved(fields.iter().map(|(_, value)| value));
    }

    fn update_base(&mut self, base: &TypedExpr) {
        match &base.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.update_base(owner),
            _ => self.expr(base, ParamMode::Own),
        }
    }

    fn owner_context(&self, owner: &TypedExpr, part: &Type, part_context: ParamMode) -> ParamMode {
        match part_context {
            ParamMode::Mut => ParamMode::Mut,
            ParamMode::Own
                if self.requires_a_mode(owner) && self.demands.moves_out_of_its_owner(part) =>
            {
                ParamMode::Own
            }
            ParamMode::Copy | ParamMode::Ref | ParamMode::Own => ParamMode::Ref,
        }
    }

    fn requires_a_mode(&self, owner: &TypedExpr) -> bool {
        if matches!(owner.ty.referent(), Type::Generic(_)) {
            return false;
        }
        match &owner.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.demands.tracks(*binding) || self.pattern_modes.contains_key(binding)
            }
            TypedExprKind::Struct(TypedStructExpr::Field(outer, _)) => self.requires_a_mode(outer),
            TypedExprKind::Control(_) => true,
            _ => false,
        }
    }

    fn control(&mut self, control: &TypedControl, context: ParamMode) {
        match control {
            TypedControl::Block(block) => self.block(block, context),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, ParamMode::Copy);
                self.expr(then, context);
                self.expr(otherwise, context);
            }
            TypedControl::Match(matched) => self.matched(matched, context),
        }
    }

    fn block(&mut self, block: &TypedBlock, context: ParamMode) {
        let last = block.items.len().checked_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Expr(tail) if Some(position) == last => self.expr(tail, context),
                item => self.expr(item.expr(), ParamMode::Own),
            }
        }
    }

    fn matched(&mut self, matched: &TypedMatch, context: ParamMode) {
        let patterns = matched.arms.iter().map(|arm| &arm.pattern);
        let binders: Vec<_> = patterns.flat_map(|pattern| pattern.binders()).collect();
        for binder in &binders {
            self.pattern_modes
                .entry(binder.binding)
                .or_insert(ParamMode::Copy);
        }
        for arm in &matched.arms {
            self.block(&arm.body, context);
        }
        let moves = binders
            .iter()
            .any(|binder| self.binder_moves(binder.binding, &binder.ty));
        let value_context = if moves {
            ParamMode::Own
        } else {
            ParamMode::Ref
        };
        self.expr(&matched.value, value_context);
    }

    fn binder_moves(&self, binding: BindingId, ty: &Type) -> bool {
        match self.pattern_modes[&binding] {
            ParamMode::Copy | ParamMode::Ref => false,
            ParamMode::Mut => true,
            ParamMode::Own => self.demands.moves_when_owned(ty),
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        let modes = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                self.demands.callee_modes(*function)
            }
            _ => {
                self.expr(callee, ParamMode::Ref);
                Vec::new()
            }
        };
        if self.recurrence.is_tail_call(arguments) {
            self.recur(arguments);
        } else {
            self.arguments(arguments, &modes);
        }
    }

    fn recur(&mut self, arguments: &[TypedArgument]) {
        let modes = self.recurrence.next_value_modes().to_vec();
        self.arguments(arguments, &modes);
    }

    fn arguments(&mut self, arguments: &[TypedArgument], modes: &[ParamMode]) {
        for (position, argument) in arguments.iter().enumerate() {
            let context = ArgumentContext::new(argument, modes.get(position).copied());
            self.expr(&argument.value, context.mode());
        }
    }

    fn require(&mut self, binding: BindingId, mode: ParamMode, span: Span) {
        if self.demands.tracks(binding) {
            self.demands.require(binding, mode, span);
        } else if let Some(required) = self.pattern_modes.get_mut(&binding) {
            *required = (*required).max(mode);
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::ModeWalk;
    use crate::core::BindingId;
    use crate::source::Span;
    use crate::types::{
        ModeDemands, ParamMode, TailRecurrence, Type, TypedDefinition, TypedProgram, TypedSource,
    };

    struct DemandsFixture {
        program: TypedProgram,
        modes: FxHashMap<BindingId, ParamMode>,
    }

    impl DemandsFixture {
        const CHANGING_FUNCTION: &str = "change";
        const PROBED_FUNCTION: &str = "probe";

        fn first_mode(text: &str) -> ParamMode {
            let program = TypedSource::expand(text).typed();
            let probe = Self::probe(&program);
            let lambda = probe.value.lambda_value().expect("the probe is a function");
            let parameters = lambda.params.iter().map(|parameter| parameter.binding);
            let next_values = lambda.params.iter().map(|_| ParamMode::Ref).collect();
            let recurrence = TailRecurrence::of(probe.binding, lambda, next_values);
            let first = lambda.params[0].binding;
            let mut fixture = Self {
                program,
                modes: parameters
                    .map(|binding| (binding, ParamMode::Copy))
                    .collect(),
            };
            ModeWalk::new(&mut fixture, recurrence).body(&lambda.body);
            fixture.modes[&first]
        }

        fn probe(program: &TypedProgram) -> TypedDefinition {
            let modules = program.modules.iter();
            modules
                .flat_map(|module| &module.definitions)
                .find(|definition| {
                    program.bindings.get(definition.binding).name() == Self::PROBED_FUNCTION
                })
                .expect("the source defines the probe")
                .clone()
        }
    }

    impl ModeDemands for DemandsFixture {
        fn callee_modes(&mut self, callee: BindingId) -> Vec<ParamMode> {
            let changes = self.program.bindings.get(callee).name() == Self::CHANGING_FUNCTION;
            changes.then_some(ParamMode::Mut).into_iter().collect()
        }

        fn tracks(&self, binding: BindingId) -> bool {
            self.modes.contains_key(&binding)
        }

        fn require(&mut self, binding: BindingId, mode: ParamMode, _span: Span) {
            let required = self.modes[&binding].max(mode);
            self.modes.insert(binding, required);
        }

        fn moves_when_owned(&self, ty: &Type) -> bool {
            !matches!(ty, Type::Primitive(_))
        }

        fn moves_out_of_its_owner(&self, part: &Type) -> bool {
            !part.is_reference() && self.moves_when_owned(part)
        }
    }

    #[test]
    fn a_value_passed_to_a_function_takes_the_mode_of_its_parameter() {
        let mode = DemandsFixture::first_mode(
            "(defn change (years) (push! years 1))
             (defn probe ((years (vec int))) (change years))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn a_value_passed_to_a_function_of_unknown_modes_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn keep (years) (vec years))
             (defn probe ((years (vec int))) (keep years))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_called_local_is_borrowed() {
        let mode = DemandsFixture::first_mode("(defn probe ((step (fn (int) int))) (step 1))");
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_value_passed_to_recur_takes_the_mode_of_its_parameter() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int)) (rounds int))
               (if (> rounds 0) (recur years (- rounds 1)) rounds))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_value_passed_to_a_tail_call_takes_the_mode_of_the_next_value() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int)) (rounds int))
               (if (> rounds 0) (probe years (- rounds 1)) rounds))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_value_passed_to_the_recur_of_an_inner_loop_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int)))
               (loop (kept (vec 1))
                 (if (empty? kept) (recur years) (println (len kept)))))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_value_passed_to_recur_after_a_closure_takes_the_mode_of_its_parameter() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int)) (rounds int))
               (for-each (range 0 1) (fn (step) (println step)))
               (if (> rounds 0) (recur years (- rounds 1)) rounds))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_value_changed_in_a_closure_is_changed() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (mut (vec int))))
               (for-each (range 0 1) (fn (step) (push! years step))))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn a_matched_value_is_borrowed() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int))) (match years (kept (println (len kept)))))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_matched_value_whose_binder_moves_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int))) (match years (kept kept)))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_matched_value_whose_binder_changes_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int))) (match years (kept (push! kept 1))))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_matched_value_whose_binder_is_copied_is_borrowed() {
        let mode = DemandsFixture::first_mode("(defn probe ((year int)) (match year (kept kept)))");
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_value_returned_from_a_match_arm_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int)) (year int)) (match year (0 (vec)) (_ years)))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_written_deref_borrows_its_value() {
        let mode = DemandsFixture::first_mode("(defn probe ((year (ref int))) (deref year))");
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_written_ref_borrows_its_place() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int))) (let (lent (ref years)) (println (len lent))))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_written_mut_changes_its_place() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int))) (let (lent (mut years)) (push! lent 1)))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn the_owner_of_a_read_field_is_borrowed() {
        let mode = DemandsFixture::first_mode(
            "(defstruct log :size int)
             (defn probe ((log log)) (:size log))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn the_owner_of_a_moved_pair_part_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (pair (vec int) int))) (let (kept (first years)) (len kept)))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn the_outer_owner_of_a_moved_nested_part_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (pair (pair (vec int) int) int)))
               (let (kept (first (first years))) (len kept)))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn the_matched_value_of_a_binder_with_a_moved_part_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (option (pair (vec int) int))))
               (match years
                 ((some held) (let (kept (first held)) (len kept)))
                 (none 0)))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn the_tail_of_a_block_with_a_moved_part_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (pair (vec int) int)))
               (let (kept (first (do (println \"kept\") years))) (len kept)))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn the_owner_of_a_copied_pair_part_is_borrowed() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (pair (vec int) int))) (let (kept (second years)) (println kept)))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn the_owner_of_a_changed_field_is_changed() {
        let mode = DemandsFixture::first_mode(
            "(defstruct log :years (vec int))
             (defn probe ((log log)) (push! (:years log) 1))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn a_value_stored_in_a_new_struct_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(use kernel new)
             (defstruct log :years (vec int))
             (defn probe ((years (vec int))) (new log (:years years)))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn an_updated_struct_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defstruct log :size int)
             (defn probe ((log log)) (assoc log :size 2))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn the_owner_of_an_updated_field_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defstruct part :size int)
             (defstruct log :part part)
             (defn probe ((log log)) (assoc (:part log) :size 2))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_value_stored_by_an_update_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defstruct log :years (vec int))
             (defn probe ((years (vec int)) (log log)) (assoc log :years years))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn the_test_of_an_if_is_copied() {
        let mode = DemandsFixture::first_mode("(defn probe ((ready bool)) (if ready 1 2))");
        assert_eq!(mode, ParamMode::Copy);
    }

    #[test]
    fn the_first_branch_of_an_if_takes_the_mode_of_the_if() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int)) (ready bool))
               (let (lent (ref (if ready years (vec 1)))) (println (len lent))))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn the_second_branch_of_an_if_takes_the_mode_of_the_if() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int)) (ready bool))
               (let (lent (ref (if ready (vec 1) years))) (println (len lent))))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn the_end_of_a_block_takes_the_mode_of_the_block() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int)))
               (let (lent (ref (do (println 1) years))) (println (len lent))))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_value_bound_by_let_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int))) (let (kept years) (println (len kept))))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_value_before_the_end_of_a_block_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (vec int))) (println (len (ref (do years (vec 1))))))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_value_whose_type_is_shown_is_not_used() {
        let mode =
            DemandsFixture::first_mode("(defn probe ((years (vec int))) (println (infer years)))");
        assert_eq!(mode, ParamMode::Copy);
    }

    #[test]
    fn the_payload_of_a_variant_is_moved() {
        let mode = DemandsFixture::first_mode("(defn probe ((years (vec int))) (some years))");
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_tried_value_is_moved() {
        let mode = DemandsFixture::first_mode(
            "(defn probe ((years (option (vec int)))) (some (len (try years))))",
        );
        assert_eq!(mode, ParamMode::Own);
    }
}
