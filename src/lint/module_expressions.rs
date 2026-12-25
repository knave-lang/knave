use crate::core::{CoreModule, Expr};

pub struct ModuleExpressions<'p> {
    pending: Vec<&'p Expr>,
}

impl<'p> ModuleExpressions<'p> {
    pub fn of(module: &'p CoreModule) -> Self {
        Self {
            pending: module
                .definitions()
                .map(|(_, value)| value.as_ref())
                .collect(),
        }
    }
}

impl<'p> Iterator for ModuleExpressions<'p> {
    type Item = &'p Expr;

    fn next(&mut self) -> Option<Self::Item> {
        let expr = self.pending.pop()?;
        self.pending.extend(expr.children());
        Some(expr)
    }
}
