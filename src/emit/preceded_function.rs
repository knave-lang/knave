use crate::types::{
    TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedPattern,
    TypedProgram,
};

pub(super) enum PrecedingStep<'e> {
    Items(&'e [TypedBodyItem]),
    SureArm(&'e TypedExpr, &'e TypedPattern),
}

impl<'e> PrecedingStep<'e> {
    fn binders(&self) -> Vec<&'e TypedBinder> {
        match self {
            Self::Items(items) => (items.iter())
                .filter_map(|item| match item {
                    TypedBodyItem::Let(binder, _) => Some(binder),
                    TypedBodyItem::Expr(_) => None,
                })
                .collect(),
            Self::SureArm(_, pattern) => pattern.binders(),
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
                let arm = TypedPattern::sole_sure_arm(matched, program)?;
                let binding = PrecedingStep::SureArm(&matched.value, &arm.pattern);
                Some((Some(binding), &arm.body))
            }
            _ => None,
        }
    }

    pub(super) fn follows_statements(&self) -> bool {
        !self.steps.is_empty()
    }

    pub(super) fn uses_a_local_of_its_statements(&self) -> bool {
        (self.steps.iter())
            .flat_map(PrecedingStep::binders)
            .any(|binder| self.function.mentions_local(binder.binding))
    }

    pub(super) fn steps(&self) -> &[PrecedingStep<'e>] {
        &self.steps
    }

    pub(super) fn function(&self) -> &'e TypedExpr {
        self.function
    }
}
