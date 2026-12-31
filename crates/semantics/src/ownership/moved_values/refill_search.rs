use super::MovedValues;
use super::refills::Refills;
use crate::ownership::deferred_closure_locals::ClosureLocals;
use crate::types::{
    FieldPlace, PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub(super) struct RefillSearch<'l, 'e> {
    locals: &'l ClosureLocals,
    read_before_set: Vec<FieldPlace<'e>>,
}

pub(super) struct FoundRefills<'e> {
    on_every_path: Refills<'e>,
    read_before_set: Vec<FieldPlace<'e>>,
}

impl FoundRefills<'_> {
    pub(super) fn end_moves(&self, moved: MovedValues) -> MovedValues {
        self.on_every_path.end_moves(moved)
    }

    pub(super) fn end_moves_unless_read_before_set(&self, moved: MovedValues) -> MovedValues {
        (self.on_every_path).end_moves_unless_read_before_set(moved, &self.read_before_set)
    }
}

impl<'l, 'e> RefillSearch<'l, 'e> {
    pub(super) fn new(locals: &'l ClosureLocals) -> Self {
        Self {
            locals,
            read_before_set: Vec::new(),
        }
    }

    pub(super) fn among(
        mut self,
        expressions: impl IntoIterator<Item = &'e TypedExpr>,
    ) -> FoundRefills<'e> {
        let on_every_path = self.path(expressions, &Refills::default());
        FoundRefills {
            on_every_path,
            read_before_set: self.read_before_set,
        }
    }

    fn path(
        &mut self,
        expressions: impl IntoIterator<Item = &'e TypedExpr>,
        before: &Refills<'e>,
    ) -> Refills<'e> {
        let mut refills = before.clone();
        for expr in expressions {
            self.expr(expr, &mut refills);
        }
        refills
    }

    fn expr(&mut self, expr: &'e TypedExpr, refills: &mut Refills<'e>) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) | TypedExprKind::Struct(_)
                if let Some(place) = expr.field_place() =>
            {
                self.read(place, refills)
            }
            TypedExprKind::Fn(_) => self.closure(expr, refills),
            TypedExprKind::Control(control) => self.control(control, refills),
            TypedExprKind::Assign(assignment)
                if let Some(place) = self.locals.refilled_place(assignment) =>
            {
                self.expr(&assignment.value().value, refills);
                refills.add_all([place]);
            }
            _ if let Some(call) = PassedCall::of(expr) => self.call(call, refills),
            _ => self.children(expr, refills),
        }
    }

    fn read(&mut self, place: FieldPlace<'e>, refills: &Refills<'e>) {
        if !refills.covers(&place) {
            self.read_before_set.push(place);
        }
    }

    fn closure(&mut self, closure: &'e TypedExpr, before: &Refills<'e>) {
        self.path(closure.children(), before);
    }

    fn control(&mut self, control: &'e TypedControl, refills: &mut Refills<'e>) {
        match control {
            TypedControl::Block(block) => *refills = self.path(block.expressions(), refills),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, refills);
                let then = self.path([&**then], refills);
                *refills = then.shared_with(self.path([&**otherwise], refills));
            }
            TypedControl::Match(matched) => {
                self.expr(&matched.value, refills);
                let arms = matched.arms.iter().map(|arm| arm.body.expressions());
                let paths = arms.map(|arm| self.path(arm, refills));
                if let Some(shared) = paths.reduce(Refills::shared_with) {
                    *refills = shared;
                }
            }
        }
    }

    fn call(&mut self, call: PassedCall<'e>, refills: &mut Refills<'e>) {
        match call.immediate_lambda() {
            Some(lambda) => *refills = self.path(lambda.body.expressions(), refills),
            None => self.expr(call.callee, refills),
        }
        for argument in call.arguments {
            self.expr(&argument.value, refills);
        }
    }

    fn children(&mut self, expr: &'e TypedExpr, refills: &mut Refills<'e>) {
        if let TypedExprKind::Struct(TypedStructExpr::Update(_, base, fields)) = &expr.kind {
            let base = Some(&**base).filter(|base| base.field_place().is_none());
            let listed = fields.iter().map(|(_, value)| value);
            return (base.into_iter().chain(listed)).for_each(|read| self.expr(read, refills));
        }
        for child in expr.children() {
            self.expr(child, refills);
        }
    }
}
