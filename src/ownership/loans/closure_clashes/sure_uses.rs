use super::sure_operands::SureOperands;
use crate::core::{BindingArena, ReferenceKind};
use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::types::{
    ChangedRoot, PassedCall, TypedAssignment, TypedBinder, TypedBlock, TypedBodyItem, TypedControl,
    TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr, WholeWrite,
};

pub struct SureUse<'e> {
    pub place: LoanPlace,
    pub value: &'e TypedExpr,
    pub kind: ReferenceKind,
}

pub struct SureUses<'r, 'p, 'e> {
    operands: &'r SureOperands<'p>,
    bindings: &'r BindingArena,
    found: Vec<SureUse<'e>>,
}

impl<'r, 'p, 'e> SureUses<'r, 'p, 'e> {
    const WILDCARD: &'static str = "_";

    pub fn new(operands: &'r SureOperands<'p>, bindings: &'r BindingArena) -> Self {
        Self {
            operands,
            bindings,
            found: Vec::new(),
        }
    }

    pub fn of(mut self, value: &'e TypedExpr) -> Vec<SureUse<'e>> {
        self.collect(value);
        self.found
    }

    pub fn lent_to(self, closure: &'e TypedLambda) -> Vec<SureUse<'e>> {
        if closure.facts.is_move() {
            return Vec::new();
        }
        let moved = closure.facts.moved_capture_bindings();
        (self.captured_by(closure).into_iter())
            .filter(|captured| !moved.contains(&captured.place.root()))
            .filter(|captured| !captured.value.ty.holds_function())
            .collect()
    }

    fn captured_by(mut self, closure: &'e TypedLambda) -> Vec<SureUse<'e>> {
        self.collect_block(&closure.body);
        let own = LocalDefinitions::default().of(closure);
        (self.found.into_iter())
            .filter(|captured| !own.contains(&captured.place.root()))
            .collect()
    }

    fn collect(&mut self, value: &'e TypedExpr) {
        if let Some(place) = LoanPlace::of(value) {
            return self.record(place, value, ReferenceKind::Shared);
        }
        if let TypedExprKind::Assign(assignment) = &value.kind {
            return self.collect_assignment(assignment);
        }
        if let Some(call) = PassedCall::of(value) {
            return self.collect_call(&call);
        }
        self.collect_form(value);
    }

    fn collect_form(&mut self, value: &'e TypedExpr) {
        match &value.kind {
            TypedExprKind::Fn(closure) => {
                let nested = SureUses::new(self.operands, self.bindings).captured_by(closure);
                self.found.extend(nested);
            }
            TypedExprKind::Borrow(ReferenceKind::Mutable, lent) => self.collect_changed(lent),
            TypedExprKind::Borrow(_, inner)
            | TypedExprKind::Deref(inner)
            | TypedExprKind::Struct(TypedStructExpr::Field(inner, _)) => self.collect(inner),
            TypedExprKind::Struct(TypedStructExpr::New(..)) | TypedExprKind::Variant(..) => {
                self.collect_each(value.children());
            }
            TypedExprKind::Control(control) => self.collect_control(control),
            _ => {}
        }
    }

    fn collect_assignment(&mut self, assignment: &'e TypedAssignment) {
        if WholeWrite::of(assignment).is_some() {
            self.collect_changed(&assignment.place().value);
            self.collect_each(assignment.arguments.iter().map(|argument| &argument.value));
        }
    }

    fn collect_each(&mut self, values: impl IntoIterator<Item = &'e TypedExpr>) {
        for value in values {
            self.collect(value);
        }
    }

    fn collect_call(&mut self, call: &PassedCall<'e>) {
        self.collect(call.callee);
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        for (position, argument) in self.operands.evaluated(call) {
            if ChangedRoot::takes_mutably(argument, parameters.get(position)) {
                self.collect_changed(&argument.value);
            } else {
                self.collect(&argument.value);
            }
        }
    }

    fn collect_changed(&mut self, value: &'e TypedExpr) {
        match LoanPlace::of(value) {
            Some(place) => self.record(place, value, ReferenceKind::Mutable),
            None => self.collect(value),
        }
    }

    fn collect_control(&mut self, control: &'e TypedControl) {
        match control {
            TypedControl::Block(block) => self.collect_block(block),
            TypedControl::If(condition, then, otherwise) => {
                self.collect_each([&**condition, &**then, &**otherwise]);
            }
            TypedControl::Match(matched) => {
                self.collect_unless_left_in_place(&matched.value);
                for arm in &matched.arms {
                    self.collect_block(&arm.body);
                }
            }
        }
    }

    fn collect_block(&mut self, block: &'e TypedBlock) {
        let tail = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) if self.takes(binder) => self.collect(value),
                TypedBodyItem::Expr(value) if position == tail => self.collect(value),
                item => self.collect_unless_left_in_place(item.expr()),
            }
        }
    }

    fn collect_unless_left_in_place(&mut self, value: &'e TypedExpr) {
        if LoanPlace::of(value).is_none() {
            self.collect(value);
        }
    }

    fn takes(&self, binder: &TypedBinder) -> bool {
        self.bindings.get(binder.binding).name() != Self::WILDCARD
    }

    fn record(&mut self, place: LoanPlace, value: &'e TypedExpr, kind: ReferenceKind) {
        self.found.push(SureUse { place, value, kind });
    }
}
