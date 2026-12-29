use rustc_hash::FxHashMap;

use super::changed_locals::ChangedLocals;
use crate::core::BindingId;
use crate::ownership::subtree::ChildVisit;
use crate::types::owners::BuiltParts;
use crate::types::{
    TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedMatch, TypedPattern, TypedPatternKind,
};

#[derive(Clone, Copy)]
pub enum BoundLocal<'e> {
    Value(&'e TypedExpr),
    LoopBinder(LoopBinder<'e>),
    Whole(&'e TypedExpr, TakenPart<'e>),
    PartOf(&'e TypedExpr, TakenPart<'e>),
    Untraced(TakenPart<'e>),
    Unresolved,
}

#[derive(Clone, Copy)]
pub struct TakenPart<'e> {
    pub pattern: &'e TypedPattern,
    pub taken_from: &'e TypedMatch,
}

#[derive(Clone, Copy)]
pub struct LoopBinder<'e> {
    pub binder: &'e TypedBinder,
    pub start: &'e TypedExpr,
    pub position: usize,
}

impl BoundLocal<'_> {
    pub fn is_passed_again(&self, (holder, position): (&TypedExpr, usize)) -> bool {
        matches!(self, Self::LoopBinder(binder) if binder.position == position)
            && matches!(holder.kind, TypedExprKind::Recur(_))
    }
}

impl<'e> TakenPart<'e> {
    pub fn matched(self) -> &'e TypedExpr {
        &self.taken_from.value
    }
}

#[derive(Clone, Copy)]
struct Taking<'e> {
    local: TakenValue<'e>,
    part: TakenPart<'e>,
}

type TakenValue<'e> = fn(&'e TypedExpr, TakenPart<'e>) -> BoundLocal<'e>;

pub struct BoundLocals<'b, 'p, 'e> {
    parts: &'b BuiltParts<'p>,
    changed: ChangedLocals,
    locals: FxHashMap<BindingId, BoundLocal<'e>>,
    owners: FxHashMap<BindingId, &'e TypedExpr>,
    taken_by_binders: FxHashMap<BindingId, &'e TypedExpr>,
}

impl Taking<'_> {
    fn of_a_part(self) -> Self {
        Self {
            local: BoundLocal::PartOf,
            ..self
        }
    }
}

impl<'b, 'p, 'e> BoundLocals<'b, 'p, 'e> {
    pub fn in_value(value: &'e TypedExpr, parts: &'b BuiltParts<'p>) -> Self {
        let mut bound = Self::new(parts, ChangedLocals::in_value(value));
        bound.collect(value);
        bound
    }

    pub fn in_body(body: &'e TypedBlock, parts: &'b BuiltParts<'p>) -> Self {
        let mut bound = Self::new(parts, ChangedLocals::none());
        bound.lets(body);
        body.expressions()
            .for_each(|expression| bound.collect(expression));
        bound
    }

    fn new(parts: &'b BuiltParts<'p>, changed: ChangedLocals) -> Self {
        Self {
            parts,
            changed,
            locals: FxHashMap::default(),
            owners: FxHashMap::default(),
            taken_by_binders: FxHashMap::default(),
        }
    }

    pub fn of(&self, value: &TypedExpr) -> Option<BoundLocal<'e>> {
        Self::binding_of(value).and_then(|binding| self.locals.get(&binding).copied())
    }

    pub fn binds(&self, binding: BindingId) -> bool {
        self.locals.contains_key(&binding)
    }

    pub fn owner(&self, value: &TypedExpr) -> Option<&'e TypedExpr> {
        Self::binding_of(value).and_then(|binding| self.owners.get(&binding).copied())
    }

    pub fn taken_by_binder(&self, binder: &TypedExpr) -> Option<&'e TypedExpr> {
        Self::binding_of(binder).and_then(|binding| self.taken_by_binders.get(&binding).copied())
    }

    pub fn owns(&self, value: &TypedExpr) -> bool {
        self.taken_by_binder(value).is_some()
            || self
                .owners
                .values()
                .any(|owned| std::ptr::eq(*owned, value))
    }

    fn binding_of(value: &TypedExpr) -> Option<BindingId> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(binding),
            _ => None,
        }
    }

    fn collect(&mut self, expr: &'e TypedExpr) {
        self.bind(expr);
        ChildVisit::of(expr).each(&mut |child| self.collect(child));
    }

    fn bind(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.lets(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.arms(matched),
            TypedExprKind::Call(callee, arguments)
                if let TypedExprKind::Fn(body) = &callee.kind =>
            {
                self.loop_binders(body, arguments)
            }
            _ => {}
        }
    }

    fn arms(&mut self, matched: &'e TypedMatch) {
        for arm in &matched.arms {
            for binder in arm.pattern.binders() {
                self.taken_by_binders.insert(binder.binding, &matched.value);
            }
            let part = TakenPart {
                pattern: &arm.pattern,
                taken_from: matched,
            };
            let taking = Taking {
                local: BoundLocal::Whole,
                part,
            };
            self.pattern(&arm.pattern, &matched.value, taking);
            self.lets(&arm.body);
        }
    }

    fn pattern(&mut self, pattern: &'e TypedPattern, scrutinee: &'e TypedExpr, taking: Taking<'e>) {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => {
                self.locals
                    .insert(binder.binding, (taking.local)(scrutinee, taking.part));
            }
            TypedPatternKind::Variant(variant, parts) => {
                let built = self.bound_value(scrutinee);
                for (position, part) in parts.iter().enumerate() {
                    let selected = self.parts.variant_part(built, *variant, position);
                    let selects_whole = selected.is_some_and(|value| std::ptr::eq(value, built));
                    let part_taking = if selects_whole {
                        taking.of_a_part()
                    } else {
                        taking
                    };
                    self.part(part, selected, part_taking);
                }
            }
            TypedPatternKind::Struct(structure, parts) => {
                let selected = self.parts.whole_struct(scrutinee, *structure);
                for part in parts {
                    self.part(part, selected, taking.of_a_part());
                }
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
        }
    }

    fn part(
        &mut self,
        pattern: &'e TypedPattern,
        selected: Option<&'e TypedExpr>,
        taking: Taking<'e>,
    ) {
        match selected {
            Some(value) => self.pattern(pattern, value, taking),
            None => {
                for binder in pattern.binders() {
                    self.locals
                        .insert(binder.binding, BoundLocal::Untraced(taking.part));
                }
            }
        }
    }

    fn bound_value(&self, value: &'e TypedExpr) -> &'e TypedExpr {
        match self.of(value) {
            Some(BoundLocal::Value(bound)) => self.bound_value(bound),
            _ => value,
        }
    }

    fn loop_binders(&mut self, body: &'e TypedLambda, arguments: &'e [TypedArgument]) {
        for (position, (parameter, argument)) in body.params.iter().zip(arguments).enumerate() {
            self.taken_by_binders
                .insert(parameter.binding, &argument.value);
            self.bind_local(
                parameter.binding,
                BoundLocal::LoopBinder(LoopBinder {
                    binder: parameter,
                    start: &argument.value,
                    position,
                }),
            );
        }
        self.lets(&body.body);
    }

    fn lets(&mut self, block: &'e TypedBlock) {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                self.bind_local(binder.binding, BoundLocal::Value(value));
                self.bind_owner(binder, value);
            }
        }
    }

    fn bind_owner(&mut self, binder: &TypedBinder, value: &'e TypedExpr) {
        if !binder.ty.is_reference() {
            self.owners.insert(binder.binding, value);
        }
    }

    fn bind_local(&mut self, binding: BindingId, local: BoundLocal<'e>) {
        let local = if self.changed.contains(binding) {
            BoundLocal::Unresolved
        } else {
            local
        };
        self.locals.insert(binding, local);
    }
}
