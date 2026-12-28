use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{
    Arm, Binder, BindingArena, BindingId, Block, BodyItem, Control, Expr, ExprKind, FieldLabel,
    KeyedPath, Lambda, Leaf, PathStep, Pattern, PatternArguments, PatternKind, PatternPart, Push,
    StructExpr,
};

pub(in crate::types) struct CopiedExpr<'b> {
    bindings: &'b mut BindingArena,
    renamed: FxHashMap<BindingId, BindingId>,
}

impl<'b> CopiedExpr<'b> {
    pub(in crate::types) fn new(bindings: &'b mut BindingArena) -> Self {
        Self {
            bindings,
            renamed: FxHashMap::default(),
        }
    }

    pub(in crate::types) fn of(&mut self, expr: &Expr) -> Expr {
        let kind = match expr.kind() {
            ExprKind::Leaf(Leaf::Var(binding)) => ExprKind::Leaf(Leaf::Var(self.known(*binding))),
            ExprKind::Leaf(leaf) => ExprKind::Leaf(leaf.clone()),
            ExprKind::Fn(lambda) => ExprKind::Fn(Rc::new(self.lambda(lambda))),
            ExprKind::Control(control) => ExprKind::Control(self.control(control)),
            ExprKind::Struct(structure) => ExprKind::Struct(self.structure(structure)),
            ExprKind::LabeledVariant(variant, fields) => {
                ExprKind::LabeledVariant(*variant, self.fields(fields))
            }
            other => self.composite(other),
        };
        Expr::new(kind, expr.span()).passed_by(expr.passing_expansion())
    }

    fn composite(&mut self, kind: &ExprKind) -> ExprKind {
        match kind {
            ExprKind::Call(callee, arguments) => {
                ExprKind::Call(self.boxed(callee), self.each(arguments))
            }
            ExprKind::Recur(arguments) => ExprKind::Recur(self.each(arguments)),
            ExprKind::Variant(variant, arguments) => {
                ExprKind::Variant(*variant, self.each(arguments))
            }
            other => self.wrapper(other),
        }
    }

    fn wrapper(&mut self, kind: &ExprKind) -> ExprKind {
        match kind {
            ExprKind::Try(value) => ExprKind::Try(self.boxed(value)),
            ExprKind::Infer(value) => ExprKind::Infer(self.boxed(value)),
            ExprKind::Borrow(kind, value) => ExprKind::Borrow(*kind, self.boxed(value)),
            ExprKind::Deref(value) => ExprKind::Deref(self.boxed(value)),
            other => self.collection(other),
        }
    }

    fn collection(&mut self, kind: &ExprKind) -> ExprKind {
        match kind {
            ExprKind::Assoc(path) => ExprKind::Assoc(self.path(path)),
            ExprKind::SetAt(path) => ExprKind::SetAt(self.path(path)),
            ExprKind::MapAt(operation, value, arguments) => {
                ExprKind::MapAt(*operation, self.boxed(value), self.each(arguments))
            }
            ExprKind::PushAt(push) => ExprKind::PushAt(Push {
                target: self.boxed(&push.target),
                item: self.boxed(&push.item),
            }),
            _ => unreachable!("the callers match every other form"),
        }
    }

    fn boxed(&mut self, expr: &Expr) -> Box<Expr> {
        Box::new(self.of(expr))
    }

    fn each(&mut self, exprs: &[Expr]) -> Vec<Expr> {
        exprs.iter().map(|expr| self.of(expr)).collect()
    }

    fn path(&mut self, path: &KeyedPath) -> KeyedPath {
        KeyedPath {
            value: self.boxed(&path.value),
            steps: (path.steps.iter())
                .map(|step| match step {
                    PathStep::Field(label) => PathStep::Field(label.clone()),
                    PathStep::Key(key) => PathStep::Key(self.of(key)),
                })
                .collect(),
            item: self.boxed(&path.item),
        }
    }

    fn fields(&mut self, fields: &[(FieldLabel, Expr)]) -> Vec<(FieldLabel, Expr)> {
        (fields.iter())
            .map(|(label, value)| (label.clone(), self.of(value)))
            .collect()
    }

    fn structure(&mut self, structure: &StructExpr) -> StructExpr {
        match structure {
            StructExpr::New(binding, fields) => StructExpr::New(*binding, self.fields(fields)),
            StructExpr::Update(base, fields) => {
                StructExpr::Update(self.boxed(base), self.fields(fields))
            }
            StructExpr::Field(value, label) => StructExpr::Field(self.boxed(value), label.clone()),
        }
    }

    fn control(&mut self, control: &Control) -> Control {
        match control {
            Control::Block(block) => Control::Block(self.block(block)),
            Control::If(test, then, otherwise) => {
                Control::If(self.boxed(test), self.boxed(then), self.boxed(otherwise))
            }
            Control::Match(value, arms) => {
                let value = self.boxed(value);
                Control::Match(value, arms.iter().map(|arm| self.arm(arm)).collect())
            }
        }
    }

    fn lambda(&mut self, lambda: &Lambda) -> Lambda {
        Lambda {
            params: (lambda.params.iter())
                .map(|param| self.binder(param))
                .collect(),
            body: self.block(&lambda.body),
            ..lambda.clone()
        }
    }

    fn block(&mut self, block: &Block) -> Block {
        let items = block.items.iter().map(|item| match item {
            BodyItem::Let(binder, value) => {
                let value = self.of(value);
                BodyItem::Let(self.binder(binder), value)
            }
            BodyItem::Expr(expr) => BodyItem::Expr(self.of(expr)),
        });
        Block {
            items: items.collect(),
        }
    }

    fn arm(&mut self, arm: &Arm) -> Arm {
        Arm {
            pattern: self.pattern(&arm.pattern),
            body: self.block(&arm.body),
            span: arm.span,
        }
    }

    fn pattern(&mut self, pattern: &Pattern) -> Pattern {
        let kind = match &pattern.kind {
            PatternKind::Wildcard | PatternKind::Literal(_) => pattern.kind.clone(),
            PatternKind::Bind(binding) => PatternKind::Bind(self.fresh(*binding)),
            PatternKind::BareName {
                name,
                binding,
                candidates,
                outer,
            } => PatternKind::BareName {
                name: Rc::clone(name),
                outer: outer.map(|outer| self.known(outer)),
                binding: self.fresh(*binding),
                candidates: candidates.clone(),
            },
            PatternKind::Variant(binding, arguments) => {
                PatternKind::Variant(*binding, self.arguments(arguments))
            }
            PatternKind::Struct(binding, arguments) => {
                PatternKind::Struct(*binding, self.arguments(arguments))
            }
            PatternKind::ShortVariant {
                name,
                candidates,
                arguments,
            } => PatternKind::ShortVariant {
                name: Rc::clone(name),
                candidates: candidates.clone(),
                arguments: self.arguments(arguments),
            },
        };
        Pattern::new(kind, pattern.span)
    }

    fn arguments(&mut self, arguments: &PatternArguments) -> PatternArguments {
        let parts = arguments.parts.iter().map(|part| match part {
            PatternPart::Positional(pattern) => PatternPart::Positional(self.pattern(pattern)),
            PatternPart::Labeled(label, pattern) => PatternPart::Labeled(
                label.clone(),
                pattern.as_ref().map(|pattern| self.pattern(pattern)),
            ),
        });
        PatternArguments {
            parts: parts.collect(),
        }
    }

    fn binder(&mut self, binder: &Binder) -> Binder {
        Binder {
            binding: self.fresh(binder.binding),
            ..binder.clone()
        }
    }

    fn fresh(&mut self, binding: BindingId) -> BindingId {
        let copy = self.bindings.add(self.bindings.get(binding).clone());
        let origin = self.bindings.origins().of(binding);
        self.bindings.set_origin(copy, origin);
        self.renamed.insert(binding, copy);
        copy
    }

    fn known(&self, binding: BindingId) -> BindingId {
        self.renamed.get(&binding).copied().unwrap_or(binding)
    }
}
