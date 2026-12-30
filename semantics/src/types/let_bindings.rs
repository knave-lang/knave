use super::mode_walk::ChildVisit;
use super::typed::{
    TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
};

pub struct LetBindings<'e> {
    pending: Vec<LetWalkStep<'e>>,
}

enum LetWalkStep<'e> {
    Visit(&'e TypedExpr),
    Yield(&'e TypedBinder, &'e TypedExpr),
}

impl<'e> LetBindings<'e> {
    pub(super) fn in_expression(expr: &'e TypedExpr) -> Self {
        Self {
            pending: vec![LetWalkStep::Visit(expr)],
        }
    }

    pub(super) fn in_block(block: &'e TypedBlock) -> Self {
        let mut bindings = Self {
            pending: Vec::new(),
        };
        bindings.visit_block(block);
        bindings
    }

    fn visit(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.visit_block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.visit_block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                matched
                    .arms
                    .iter()
                    .rev()
                    .for_each(|arm| self.visit_block(&arm.body));
                self.pending.push(LetWalkStep::Visit(&matched.value));
            }
            _ => self.visit_children(expr),
        }
    }

    fn visit_children(&mut self, expr: &'e TypedExpr) {
        let first = self.pending.len();
        ChildVisit::of(expr).each(&mut |child| self.pending.push(LetWalkStep::Visit(child)));
        self.pending[first..].reverse();
    }

    fn visit_block(&mut self, block: &'e TypedBlock) {
        for item in block.items.iter().rev() {
            self.pending.push(LetWalkStep::Visit(item.expr()));
            if let TypedBodyItem::Let(binder, value) = item {
                self.pending.push(LetWalkStep::Yield(binder, value));
            }
        }
    }
}

impl<'e> Iterator for LetBindings<'e> {
    type Item = (&'e TypedBinder, &'e TypedExpr);

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(step) = self.pending.pop() {
            match step {
                LetWalkStep::Yield(binder, value) => return Some((binder, value)),
                LetWalkStep::Visit(expr) => self.visit(expr),
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use crate::typed_fixtures::TypedProgramFixture;

    #[test]
    fn a_walk_yields_the_bindings_of_the_arguments_of_a_call_in_order() {
        let fixture = TypedProgramFixture::new(
            "(defn total (n)
               (+ (do (local first (* n 2)) (println first) first)
                  (do (local second (* n 3)) (println second) second)))",
        );
        let starts: Vec<_> = (fixture.lambda("total").body.let_bindings())
            .map(|(binder, _)| binder.span.start())
            .collect();
        assert_eq!(starts.len(), 2);
        assert!(starts.is_sorted());
    }
}
