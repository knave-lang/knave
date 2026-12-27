use super::body_flows::BodyFlows;
use super::in_place_call::InPlaceCall;
use crate::types::{
    TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedMatch,
};

pub(super) struct NestedAliases<'f, 'r> {
    flows: &'f mut BodyFlows<'r>,
}

impl<'f, 'r> NestedAliases<'f, 'r> {
    pub(super) fn collected_by(flows: &'f mut BodyFlows<'r>) -> Self {
        Self { flows }
    }

    pub(super) fn block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.expr(value);
                    self.flows.widen([(binder.binding, value)]);
                }
                TypedBodyItem::Expr(expr) => self.expr(expr),
            }
        }
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            TypedExprKind::Call(callee, arguments)
                if let TypedExprKind::Fn(lambda) = &callee.kind =>
            {
                self.called_in_place(lambda, arguments);
            }
            _ => {
                for child in expr.children() {
                    self.expr(child);
                }
            }
        }
    }

    fn called_in_place(&mut self, lambda: &TypedLambda, arguments: &[TypedArgument]) {
        for argument in arguments {
            self.expr(&argument.value);
        }
        let call = InPlaceCall::new(lambda, arguments);
        self.flows.widen(call.first_values());
        self.block(&lambda.body);
        while self.flows.widen(call.next_values()) {
            self.block(&lambda.body);
        }
    }

    fn matched(&mut self, matched: &TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            let binders = arm.pattern.binders().into_iter();
            (self.flows).widen(binders.map(|binder| (binder.binding, &*matched.value)));
            self.block(&arm.body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::checked_program::CheckedProgram;
    use crate::types::ParameterRole;

    struct LoopFixture;

    impl LoopFixture {
        fn stored(body: &str) -> Vec<String> {
            let checked = CheckedProgram::of(&format!(
                "(defn probe! ((place (mut (option (ref str)))) (next (option (ref str))) (other (option (ref str))))
                   (prn other)
                   {body})
                 (defn main () (prn 1))"
            ));
            let lambda = checked.lambda("probe!");
            let regions = &checked.program().ownership.regions;
            let stored = regions.of(ParameterRole::StoredValue, lambda);
            (checked.parameter_names(lambda, &stored).into_iter())
                .map(str::to_string)
                .collect()
        }
    }

    #[test]
    fn a_loop_stores_the_value_that_a_later_round_receives() {
        let stored = LoopFixture::stored(
            "(set! place (loop (held other count 0) (if (< count 1) (recur next (+ count 1)) held)))",
        );
        assert_eq!(stored, ["next", "other"]);
    }

    #[test]
    fn a_loop_binding_stored_inside_the_loop_stores_each_value_it_receives() {
        let stored = LoopFixture::stored(
            "(loop (held other count 0) (if (< count 1) (recur next (+ count 1)) (set! place held)))",
        );
        assert_eq!(stored, ["next", "other"]);
    }

    #[test]
    fn a_value_that_a_loop_passes_through_two_bindings_is_stored() {
        let stored = LoopFixture::stored(
            "(set! place (loop (held none following other count 0)
               (if (< count 2) (recur following next (+ count 1)) held)))",
        );
        assert_eq!(stored, ["next", "other"]);
    }

    #[test]
    fn a_value_that_reaches_a_stored_binding_after_two_rounds_is_stored() {
        let stored = LoopFixture::stored(
            "(loop (held none following other count 0)
               (if (< count 2) (recur following next (+ count 1)) (set! place held)))",
        );
        assert_eq!(stored, ["next", "other"]);
    }

    #[test]
    fn a_loop_that_stores_nothing_shares_no_parameter() {
        let stored = LoopFixture::stored(
            "(prn (loop (held other count 0) (if (< count 1) (recur next (+ count 1)) held)))",
        );
        assert!(stored.is_empty());
    }
}
