use rustc_hash::{FxHashMap, FxHashSet};

use super::mentioned_locals::MentionedLocals;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

#[derive(Default)]
pub struct LaterUses {
    mentions: FxHashMap<BindingId, Vec<Span>>,
    repeated: FxHashSet<BindingId>,
}

impl LaterUses {
    pub fn of(definition: &TypedExpr) -> Self {
        let mut search = MentionSearch::default();
        match &definition.kind {
            TypedExprKind::Fn(lambda) => search.body(lambda),
            _ => search.expr(definition),
        }
        search.found
    }

    pub fn is_used_after(&self, local: BindingId, code: &TypedExpr) -> bool {
        let all = self.mentions.get(&local).map_or(&[][..], Vec::as_slice);
        let within = Self::mentions_within(code, local);
        let (earlier, last) = all.split_at(all.len().saturating_sub(within.len()));
        let is_within = |span: &Span| within.contains(span);
        let is_last = last.iter().all(is_within) && !earlier.iter().any(is_within);
        self.repeated.contains(&local) || !is_last
    }

    fn mentions_within(code: &TypedExpr, local: BindingId) -> Vec<Span> {
        let locals = MentionedLocals::of(code).into_iter();
        locals
            .filter(|(binding, _)| *binding == local)
            .map(|(_, mention)| mention.span)
            .collect()
    }
}

#[derive(Default)]
struct MentionSearch {
    found: LaterUses,
    repeating_code: usize,
    bound_in: FxHashMap<BindingId, usize>,
}

impl MentionSearch {
    fn body(&mut self, lambda: &TypedLambda) {
        self.bind(lambda.binders().map(|binder| binder.binding));
        lambda.body.expressions().for_each(|expr| self.expr(expr));
    }

    fn bind(&mut self, bindings: impl Iterator<Item = BindingId>) {
        let bound = bindings.map(|binding| (binding, self.repeating_code));
        self.bound_in.extend(bound);
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.mention(*binding, expr.span),
            TypedExprKind::Fn(lambda) => self.repeating_body(lambda),
            TypedExprKind::Call(callee, arguments)
                if let Some(lambda) = TypedLambda::inlinable_literal(callee) =>
            {
                (arguments.iter()).for_each(|argument| self.expr(&argument.value));
                if lambda.body.expressions().any(Self::recurs) {
                    self.repeating_body(lambda);
                } else {
                    self.body(lambda);
                }
            }
            _ => {
                self.bind(expr.binders().into_iter().map(|binder| binder.binding));
                (expr.children().into_iter()).for_each(|child| self.expr(child));
            }
        }
    }

    fn recurs(expr: &TypedExpr) -> bool {
        matches!(expr.kind, TypedExprKind::Recur(_))
            || expr.children().into_iter().any(Self::recurs)
    }

    fn repeating_body(&mut self, lambda: &TypedLambda) {
        self.repeating_code += 1;
        self.body(lambda);
        self.repeating_code -= 1;
    }

    fn mention(&mut self, binding: BindingId, span: Span) {
        self.found.mentions.entry(binding).or_default().push(span);
        let is_bound_outside =
            (self.bound_in.get(&binding)).is_none_or(|bound| *bound < self.repeating_code);
        if is_bound_outside {
            self.found.repeated.insert(binding);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LaterUses, MentionedLocals};
    use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgramFixture};

    struct LaterFixture {
        typed: TypedProgramFixture,
    }

    impl LaterFixture {
        fn is_used_after_the_change(body: &str) -> bool {
            let fixture = Self {
                typed: TypedProgramFixture::new(&format!(
                    "(defn change! (watched) (push! watched 1))
                     (defn main () {body})"
                )),
            };
            let definition = fixture.typed.definition_value("main");
            let call = fixture.change(definition).expect("the body calls change!");
            let (watched, _) = MentionedLocals::of(call)[0];
            LaterUses::of(definition).is_used_after(watched, call)
        }

        fn change<'e>(&self, expr: &'e TypedExpr) -> Option<&'e TypedExpr> {
            if let TypedExprKind::Call(callee, _) = &expr.kind
                && let TypedExprKind::Leaf(TypedLeaf::Global(callee)) = &callee.kind
                && self.typed.program().bindings.get(*callee).name() == "change!"
            {
                return Some(expr);
            }
            let mut children = expr.children().into_iter();
            children.find_map(|child| self.change(child))
        }

        fn assert_each(bodies: &[&str], expected: bool) {
            for body in bodies {
                assert_eq!(Self::is_used_after_the_change(body), expected, "{body}");
            }
        }
    }

    #[test]
    fn a_local_whose_last_mention_is_in_the_code_is_not_used_after() {
        LaterFixture::assert_each(
            &[
                "(let (watched (vec 1)) (change! watched))",
                "(let (watched (vec 1)) (println (len watched)) (change! watched) (println 2))",
                "(loop (i 0) (let (watched (vec 1)) (change! watched)) (if (< i 1) (recur (+ i 1)) (do)))",
                "((fn (n) (let (watched (vec n)) (change! watched))) 1)",
                "(let (watched (vec 1)) ((fn (n) (change! watched) (println n)) 1))",
            ],
            false,
        );
    }

    #[test]
    fn a_local_that_later_code_mentions_is_used_after() {
        LaterFixture::assert_each(
            &[
                "(let (watched (vec 1)) (change! watched) (println (len watched)))",
                "(let (watched (vec 1)) ((fn (n) (change! watched)) 1) (println (len watched)))",
            ],
            true,
        );
    }

    #[test]
    fn a_local_that_repeating_code_mentions_is_used_after() {
        LaterFixture::assert_each(
            &[
                "(let (watched (vec 1)) (loop (i 0) (change! watched) (if (< i 1) (recur (+ i 1)) (do))))",
                "(let (watched (vec 1) again (fn () (change! watched))) (again))",
            ],
            true,
        );
    }
}
