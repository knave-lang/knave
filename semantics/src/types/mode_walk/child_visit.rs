use crate::types::{PassedCall, TypedControl, TypedExpr, TypedExprKind};

pub struct ChildVisit<'e> {
    parent: &'e TypedExpr,
}

impl<'e> ChildVisit<'e> {
    pub fn of(parent: &'e TypedExpr) -> Self {
        Self { parent }
    }

    pub fn each(self, visit: &mut impl FnMut(&'e TypedExpr)) {
        match &self.parent.kind {
            TypedExprKind::Leaf(_) => {}
            TypedExprKind::Fn(lambda) => lambda.body.expressions().for_each(visit),
            TypedExprKind::Control(TypedControl::Block(block)) => {
                block.expressions().for_each(visit);
            }
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(self.parent) => {
                visit(callee);
                (arguments.iter()).for_each(|argument| visit(&argument.value));
            }
            _ => self.parent.children().into_iter().for_each(visit),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ChildVisit;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::TypedExpr;

    struct VisitFixture {
        typed: TypedProgramFixture,
    }

    impl VisitFixture {
        const SOURCE: &str = "
            (defn step (n)
              (local doubled (* n 2))
              (local next (fn (m) (+ m doubled)))
              (println doubled)
              (if (> n 3) (next n) (match (some n) ((some m) (next m)) (none 0))))";

        fn new() -> Self {
            Self {
                typed: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn assert_visits_each_child_below(expr: &TypedExpr) {
            let mut visited = Vec::new();
            ChildVisit::of(expr).each(&mut |child| visited.push(std::ptr::from_ref(child)));
            let children = expr.children();
            assert!(
                visited
                    .into_iter()
                    .eq(children.iter().map(|child| std::ptr::from_ref(*child)))
            );
            children
                .into_iter()
                .for_each(Self::assert_visits_each_child_below);
        }
    }

    #[test]
    fn a_visit_reaches_the_children_in_order() {
        let fixture = VisitFixture::new();
        for expr in fixture.typed.lambda("step").body.expressions() {
            VisitFixture::assert_visits_each_child_below(expr);
        }
    }
}
