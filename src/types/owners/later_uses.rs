use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

#[derive(Default)]
pub struct LaterUses {
    mentions: FxHashMap<BindingId, Vec<Span>>,
    repeats: FxHashMap<BindingId, usize>,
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
        let inner = Self::within(code);
        let within = inner.mentions.get(&local).map_or(&[][..], Vec::as_slice);
        let earlier = &all[..all.len().saturating_sub(within.len())];
        self.repeats_of(local) > inner.repeats_of(local)
            || earlier.iter().any(|span| within.contains(span))
    }

    fn within(code: &TypedExpr) -> Self {
        let mut search = MentionSearch::default();
        search.expr(code);
        search.found
    }

    fn repeats_of(&self, local: BindingId) -> usize {
        self.repeats.get(&local).copied().unwrap_or_default()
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
        let bound_in = self.bound_in.get(&binding).copied().unwrap_or_default();
        *self.found.repeats.entry(binding).or_default() += self.repeating_code - bound_in;
    }
}

#[cfg(test)]
mod tests {
    use super::LaterUses;
    use crate::types::owners::MentionedLocals;
    use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgramFixture};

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
            Self::is_used_after(definition, call, call)
        }

        fn is_used_after_the_call(body: &str) -> bool {
            let typed =
                TypedProgramFixture::new(&format!("(defn main () (let (watched (vec 1)) {body}))"));
            let definition = typed.definition_value("main");
            let call = Self::call_with_a_closure(definition).expect("the body passes a closure");
            Self::is_used_after(definition, call, call)
        }

        fn is_used_after(definition: &TypedExpr, change: &TypedExpr, code: &TypedExpr) -> bool {
            let watched = (MentionedLocals::of(change).into_iter())
                .find(|(_, mention)| matches!(mention.ty, Type::Named(..)))
                .map(|(local, _)| local);
            LaterUses::of(definition).is_used_after(watched.expect("a vector changes"), code)
        }

        fn call_with_a_closure(expr: &TypedExpr) -> Option<&TypedExpr> {
            let passes = matches!(&expr.kind, TypedExprKind::Call(callee, arguments)
                if matches!(callee.kind, TypedExprKind::Leaf(_))
                    && (arguments.iter())
                        .any(|argument| matches!(argument.value.kind, TypedExprKind::Fn(_))));
            if passes {
                return Some(expr);
            }
            (expr.children().into_iter()).find_map(Self::call_with_a_closure)
        }

        fn change<'e>(&self, expr: &'e TypedExpr) -> Option<&'e TypedExpr> {
            if let TypedExprKind::Call(callee, _) = &expr.kind
                && let TypedExprKind::Leaf(TypedLeaf::Global(callee, _)) = &callee.kind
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
    fn code_that_holds_every_repeat_of_a_mention_leaves_no_later_use() {
        let change = "(map-some (some 1) (fn (n) (push! watched n)))";
        assert!(!LaterFixture::is_used_after_the_call(change));
        let repeated = format!("(loop (i 0) {change} (if (< i 1) (recur (+ i 1)) (do)))");
        assert!(LaterFixture::is_used_after_the_call(&repeated));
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
