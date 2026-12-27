use crate::types::{
    PassedCall, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedMatch,
};

#[derive(Clone, Copy)]
pub struct PathStep<'e> {
    form: &'e TypedExpr,
    item: &'e TypedExpr,
}

impl<'e> PathStep<'e> {
    pub fn first_of(path: &[&'e TypedExpr]) -> Self {
        Self {
            form: path[0],
            item: path[1],
        }
    }

    pub fn outer_call(self) -> Option<PassedCall<'e>> {
        PassedCall::of(self.form)
    }

    pub fn passed_argument(self) -> Option<(PassedCall<'e>, usize)> {
        let call = self.outer_call()?;
        let mut arguments = call.arguments.iter();
        let position = arguments.position(|argument| std::ptr::eq(&argument.value, self.item))?;
        Some((call, position))
    }

    pub fn block(self) -> Option<&'e TypedBlock> {
        match &self.form.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => Some(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.arm_body(matched),
            _ => None,
        }
    }

    pub fn binds_a_local(self) -> bool {
        (self.block().into_iter())
            .flat_map(|block| &block.items)
            .any(|item| {
                matches!(item, TypedBodyItem::Let(_, bound) if std::ptr::eq(bound, self.item))
            })
    }

    fn arm_body(self, matched: &'e TypedMatch) -> Option<&'e TypedBlock> {
        let mut bodies = matched.arms.iter().map(|arm| &arm.body);
        bodies.find(|body| {
            body.expressions()
                .any(|expression| std::ptr::eq(expression, self.item))
        })
    }

    pub fn starts_a_statement(self) -> bool {
        match &self.form.kind {
            TypedExprKind::Control(_) | TypedExprKind::Fn(_) => true,
            TypedExprKind::Call(callee, _) => TypedLambda::inlinable_literal(callee).is_some(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PathStep;
    use crate::emit::test_program::TestProgram;

    struct StepFixture;

    impl StepFixture {
        const SOURCE: &'static str = "
            (type make (fn () int))
            (defn make () 1)
            (defn local-value () (local x (do (local v (make)) (+ v 1))) x)
            (defn last-form () (local x (do (local v 1) (println v) (make))) x)
            (defn argument () (local x (+ (make) 1)) x)
            (defn main () (println (local-value) (last-form) (argument)))";

        fn binds_a_local(function: &str) -> bool {
            let program = TestProgram::with_inferred_modes(Self::SOURCE);
            let path = program.path_to(program.last_let_value(function), "(make)");
            PathStep::first_of(&path[path.len() - 2..]).binds_a_local()
        }
    }

    #[test]
    fn only_the_value_of_a_local_binds_a_local() {
        assert!(StepFixture::binds_a_local("local-value"));
        assert!(!StepFixture::binds_a_local("last-form"));
        assert!(!StepFixture::binds_a_local("argument"));
    }
}
