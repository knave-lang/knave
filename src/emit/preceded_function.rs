use super::lent_locals::LentLocals;
use crate::core::BindingId;
use crate::types::{
    TypedArm, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
    TypedProgram,
};

pub(super) enum PrecedingStep<'e> {
    Items(&'e [TypedBodyItem]),
    SureArm(&'e TypedMatch, &'e TypedArm),
}

impl<'e> PrecedingStep<'e> {
    fn bound_values(&self) -> Vec<(BindingId, &'e TypedExpr)> {
        match self {
            Self::Items(items) => (items.iter())
                .filter_map(|item| match item {
                    TypedBodyItem::Let(binder, value) => Some((binder.binding, value)),
                    TypedBodyItem::Expr(_) => None,
                })
                .collect(),
            Self::SureArm(matched, arm) => (arm.pattern.binders().into_iter())
                .map(|binder| (binder.binding, matched.value.as_ref()))
                .collect(),
        }
    }
}

pub(super) struct PrecededFunction<'e> {
    steps: Vec<PrecedingStep<'e>>,
    function: &'e TypedExpr,
}

impl<'e> PrecededFunction<'e> {
    pub(super) fn at_the_tail(value: &'e TypedExpr, program: &TypedProgram) -> Self {
        let whole = Self {
            steps: Vec::new(),
            function: value,
        };
        whole.nearer_the_tail(program)
    }

    fn nearer_the_tail(mut self, program: &TypedProgram) -> Self {
        let Some((binding, body)) = self.entered(program) else {
            return self;
        };
        let Some((TypedBodyItem::Expr(tail), leading)) = body.items.split_last() else {
            return self;
        };
        self.steps.extend(binding);
        self.steps.push(PrecedingStep::Items(leading));
        self.function = tail;
        self.nearer_the_tail(program)
    }

    fn entered(
        &self,
        program: &TypedProgram,
    ) -> Option<(Option<PrecedingStep<'e>>, &'e TypedBlock)> {
        match &self.function.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => Some((None, block)),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                let arm = matched.sole_sure_arm(program)?;
                let binding = PrecedingStep::SureArm(matched, arm);
                Some((Some(binding), &arm.body))
            }
            _ => None,
        }
    }

    pub(super) fn follows_statements(&self) -> bool {
        !self.steps.is_empty()
    }

    pub(super) fn uses_a_local_of_its_statements(&self) -> bool {
        !self.used_locals().is_empty()
    }

    pub(super) fn used_locals(&self) -> Vec<BindingId> {
        (self.bound_values())
            .map(|(local, _)| local)
            .filter(|local| self.function.mentions_local(*local))
            .collect()
    }

    pub(super) fn borrows_from_its_statements(&self, program: &TypedProgram) -> bool {
        LentLocals::stand_behind(program, self.bound_values().collect(), &self.used_locals())
    }

    fn bound_values(&self) -> impl Iterator<Item = (BindingId, &'e TypedExpr)> {
        self.steps.iter().flat_map(PrecedingStep::bound_values)
    }

    pub(super) fn steps(&self) -> &[PrecedingStep<'e>] {
        &self.steps
    }

    pub(super) fn function(&self) -> &'e TypedExpr {
        self.function
    }
}
