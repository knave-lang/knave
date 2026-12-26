use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, BodyItem, Expr, ExprKind, Lambda, Leaf, ParsedTemplate, StructExpr};
use crate::expand::Program;

pub struct EffectFreeFunctions<'p> {
    program: &'p Program,
    values: OnceCell<FxHashMap<BindingId, &'p Expr>>,
}

impl<'p> EffectFreeFunctions<'p> {
    pub fn new(program: &'p Program) -> Self {
        Self {
            program,
            values: OnceCell::new(),
        }
    }

    pub fn is_operator(&self, callee: &Expr) -> bool {
        self.called_template(callee)
            .is_some_and(|template| template.operation().is_effect_free_operator())
    }

    pub fn is_operator_that_keeps_its_arguments(&self, callee: &Expr) -> bool {
        self.called_template(callee).is_some_and(|template| {
            let operation = template.operation();
            operation.is_effect_free_operator() && operation.keeps_its_arguments()
        })
    }

    pub fn only_builds_a_struct(&self, callee: &Expr) -> bool {
        matches!(
            self.called(callee).kind(),
            ExprKind::Fn(lambda) if Self::builds_a_struct_of_names(lambda)
        )
    }

    fn called_template(&self, callee: &Expr) -> Option<ParsedTemplate> {
        match self.called(callee).kind() {
            ExprKind::Leaf(Leaf::Rust(rust)) => ParsedTemplate::parse(&rust.template).ok(),
            _ => None,
        }
    }

    fn called<'e>(&'e self, callee: &'e Expr) -> &'e Expr {
        match callee.kind() {
            ExprKind::Leaf(Leaf::Var(binding)) => {
                self.values().get(binding).copied().unwrap_or(callee)
            }
            _ => callee,
        }
    }

    fn values(&self) -> &FxHashMap<BindingId, &'p Expr> {
        self.values.get_or_init(|| {
            let modules = self.program.modules.iter();
            modules
                .flat_map(|module| module.definitions())
                .map(|(binding, value)| (binding, value.as_ref()))
                .collect()
        })
    }

    fn builds_a_struct_of_names(lambda: &Lambda) -> bool {
        let [BodyItem::Expr(body)] = lambda.body.items.as_slice() else {
            return false;
        };
        let ExprKind::Struct(StructExpr::New(_, fields)) = body.kind() else {
            return false;
        };
        fields
            .iter()
            .all(|(_, value)| matches!(value.kind(), ExprKind::Leaf(Leaf::Var(_))))
    }
}
