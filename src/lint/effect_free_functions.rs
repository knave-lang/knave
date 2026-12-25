use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use crate::core::{
    BindingId, BodyItem, Expr, ExprKind, Lambda, Leaf, ParsedTemplate, RustTemplate, StructExpr,
};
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
        matches!(
            self.called(callee).kind(),
            ExprKind::Leaf(Leaf::Rust(rust)) if Self::applies_an_operator(rust)
        )
    }

    pub fn is_constructor(&self, callee: &Expr) -> bool {
        matches!(
            self.called(callee).kind(),
            ExprKind::Fn(lambda) if Self::builds_a_struct_of_names(lambda)
        )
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

    fn applies_an_operator(rust: &RustTemplate) -> bool {
        ParsedTemplate::parse(&rust.template)
            .is_ok_and(|template| template.operation().is_effect_free_operator())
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
