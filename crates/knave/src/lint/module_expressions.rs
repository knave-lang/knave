use crate::core::{CoreModule, Expr};
use crate::source::Span;

pub struct ModuleExpression<'p> {
    pub expr: &'p Expr,
    pub parent: Option<Span>,
}

pub struct ModuleExpressions<'p> {
    pending: Vec<ModuleExpression<'p>>,
}

impl<'p> ModuleExpressions<'p> {
    pub fn of(module: &'p CoreModule) -> Self {
        let definitions = module.definitions();
        Self {
            pending: definitions
                .map(|(_, value)| ModuleExpression {
                    expr: value,
                    parent: None,
                })
                .collect(),
        }
    }
}

impl<'p> Iterator for ModuleExpressions<'p> {
    type Item = ModuleExpression<'p>;

    fn next(&mut self) -> Option<Self::Item> {
        let visited = self.pending.pop()?;
        let parent = Some(visited.expr.span());
        let children = visited.expr.children().into_iter();
        self.pending
            .extend(children.map(|expr| ModuleExpression { expr, parent }));
        Some(visited)
    }
}
