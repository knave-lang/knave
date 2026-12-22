use super::call_slots::CallSlots;
use super::callee_hold::CalleeHold;
use super::callee_slots::CalleeSlots;
use super::holder_slots::HolderSlots;
use super::local_slots::LocalSlots;
use super::planned_program::PlannedProgram;
use super::slot_arena::SlotArena;
use super::slot_entry::TypeReach;
use super::slot_flows::SlotFlows;
use super::slot_search::SlotSearch;
use super::slot_shapes::SlotShapes;
use super::slot_signature::SlotSignature;
use super::slot_type::SlotType;
use super::slot_view::SlotView;
use crate::core::BindingId;
use crate::types::{
    PassedCall, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl,
    TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub(super) struct FunctionSlotSearch<'a> {
    planned: PlannedProgram<'a>,
    slots: SlotArena,
    locals: LocalSlots<'a>,
    loops: Vec<Vec<Type>>,
    unnamed: usize,
}

impl<'a> FunctionSlotSearch<'a> {
    pub(super) fn of(planned: PlannedProgram<'a>, definition: &TypedDefinition) -> SlotArena {
        let mut search = Self {
            planned,
            slots: SlotArena::default(),
            locals: LocalSlots::new(planned.program, planned.plan),
            loops: Vec::new(),
            unnamed: 0,
        };
        search.definition(definition);
        search.slots
    }

    fn definition(&mut self, definition: &TypedDefinition) {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            self.expr(&definition.value, TypeReach::Written);
            return;
        };
        let function = definition.binding;
        let parameters: Vec<Type> = (lambda.params.iter())
            .map(|param| self.parameter(function, param))
            .collect();
        self.bind_params(lambda, &parameters);
        if self.planned.pointers.returned_by(function) {
            let tail = self.looping(parameters, &lambda.body, TypeReach::AfterSibling);
            let result = self.returned(&definition.value.ty, &tail);
            self.write_pointers(&result, function);
        } else {
            self.looping(parameters, &lambda.body, TypeReach::Open);
        }
    }

    fn parameter(&mut self, function: BindingId, param: &TypedBinder) -> Type {
        let held = if self.callees().takes_pointer(function, param.binding) {
            SlotType::Pointer
        } else {
            SlotType::Captured
        };
        self.shapes().holding(&param.ty, held)
    }

    fn write_pointers(&mut self, result: &Type, function: BindingId) {
        for slot in SlotView::slots_in(result) {
            self.slots.get_mut(slot).pointer_of.push(function);
        }
    }

    fn call(&mut self, call: &PassedCall, expr: &TypedExpr, reach: TypeReach) -> Type {
        match &call.callee.kind {
            TypedExprKind::Fn(lambda) => self.loop_call(lambda, call.arguments, reach),
            _ => CallSlots::new(self).call(call, expr, reach),
        }
    }

    fn loop_call(
        &mut self,
        lambda: &TypedLambda,
        arguments: &[TypedArgument],
        reach: TypeReach,
    ) -> Type {
        let values = self.values(arguments, TypeReach::Written);
        let parameters: Vec<Type> = (lambda.params.iter())
            .map(|param| self.shapes().open(&param.ty))
            .collect();
        self.bind_params(lambda, &parameters);
        self.start_loop(&values, &parameters);
        self.looping(parameters, &lambda.body, reach)
    }

    fn values(&mut self, arguments: &[TypedArgument], reach: TypeReach) -> Vec<Type> {
        (arguments.iter())
            .map(|argument| self.expr(&argument.value, reach))
            .collect()
    }

    fn start_loop(&mut self, values: &[Type], parameters: &[Type]) {
        for (value, parameter) in values.iter().zip(parameters) {
            self.flows().flow(value, parameter, TypeReach::Written);
        }
    }

    fn part_of(&mut self, expr: &TypedExpr) -> Type {
        if let TypedExprKind::Recur(arguments) = &expr.kind {
            let values = self.values(arguments, TypeReach::Open);
            let parameters = self.loops.last().cloned().unwrap_or_default();
            self.start_loop(&values, &parameters);
            return self.shapes().open(&expr.ty);
        }
        let shapes: Vec<Type> = (expr.children().into_iter())
            .map(|child| self.expr(child, TypeReach::Open))
            .collect();
        match (&expr.kind, shapes.as_slice()) {
            (TypedExprKind::Borrow(..), [shape]) => shape.clone(),
            (TypedExprKind::Try { .. }, [shape]) => (shape.referent().parts().first().copied())
                .unwrap_or(shape)
                .clone(),
            _ => self.shapes().holding(&expr.ty, SlotType::Pointer),
        }
    }

    fn leaf(&mut self, leaf: &TypedLeaf, expr: &TypedExpr) -> Type {
        let holder = match leaf {
            TypedLeaf::Local(local) => self.local(*local, &expr.ty),
            _ => self.global(expr),
        };
        self.shapes().value(holder, expr)
    }

    fn local(&mut self, local: BindingId, ty: &Type) -> Type {
        match self.locals.get(local) {
            Some(shape) => shape.clone(),
            None => self.shapes().open(ty),
        }
    }

    fn global(&mut self, name: &TypedExpr) -> Type {
        self.unnamed += 1;
        let held = self.callees().held_by_name(name, self.unnamed);
        match &name.ty {
            Type::Function(..) => {
                let signature = self.callees().signature(name, self.shapes());
                self.shapes().function(held, signature)
            }
            _ if held == SlotType::Pointer => self.shapes().holding(&name.ty, held),
            _ => self.shapes().open(&name.ty),
        }
    }

    fn closure(&mut self, lambda: &TypedLambda, expr: &TypedExpr) -> Type {
        let Some(SlotSignature { parameters, .. }) =
            (self.shapes()).signature(&expr.ty, &expr.ty, &CalleeHold::hiding(Vec::new()))
        else {
            unreachable!("a closure has a function type");
        };
        self.bind_params(lambda, &parameters);
        self.borrow_params(lambda);
        let tail = self.looping(parameters.clone(), &lambda.body, TypeReach::Open);
        let result = self.returned(&expr.ty, &tail);
        self.unnamed += 1;
        let held = SlotType::of_closure(expr, self.unnamed);
        let holder = self
            .shapes()
            .function(held, Some(SlotSignature { parameters, result }));
        self.shapes().value(holder, expr)
    }

    fn borrow_params(&mut self, lambda: &TypedLambda) {
        let borrowing = &self.planned.program.ownership.borrowing_lambdas;
        for param in &lambda.params {
            if (borrowing.values()).any(|borrowed| borrowed.contains(&param.binding)) {
                let borrowed = self.shapes().holding(&param.ty, SlotType::Captured);
                self.locals.bind(param, &borrowed);
            }
        }
    }

    fn returned(&mut self, closure: &Type, tail: &Type) -> Type {
        let Type::Function(_, _, declared) = closure else {
            unreachable!("a closure has a function type");
        };
        let result = self.shapes().open(declared);
        self.flows().flow(tail, &result, TypeReach::Open);
        result
    }

    fn bind_params(&mut self, lambda: &TypedLambda, parameters: &[Type]) {
        for (param, shape) in lambda.params.iter().zip(parameters) {
            self.locals.bind(param, shape);
        }
    }

    fn looping(&mut self, parameters: Vec<Type>, body: &TypedBlock, reach: TypeReach) -> Type {
        self.loops.push(parameters);
        let result = self.block(body, reach);
        self.loops.pop();
        result
    }

    fn control(&mut self, control: &TypedControl, expr: &TypedExpr, reach: TypeReach) -> Type {
        let values = match control {
            TypedControl::Block(block) => return self.block(block, reach),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, TypeReach::Open);
                vec![self.expr(then, reach), self.expr(otherwise, reach)]
            }
            TypedControl::Match(matched) => {
                let shape = self.expr(&matched.value, TypeReach::Open);
                (matched.arms.iter())
                    .map(|arm| {
                        self.locals.bind_pattern(&arm.pattern, &shape);
                        self.block(&arm.body, reach)
                    })
                    .collect()
            }
        };
        let merged = self.flows().merged(values, reach);
        merged.unwrap_or_else(|| self.shapes().open(&expr.ty))
    }

    fn block(&mut self, block: &TypedBlock, reach: TypeReach) -> Type {
        let last = block.items.len().saturating_sub(1);
        let mut result = Type::unit();
        for (position, item) in block.items.iter().enumerate() {
            let reach = if position == last {
                reach
            } else {
                TypeReach::Open
            };
            match item {
                TypedBodyItem::Let(binder, value) => self.let_value(binder, value),
                TypedBodyItem::Expr(value) => result = self.expr(value, reach),
            }
        }
        result
    }

    fn let_value(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        let reach = self.locals.let_reach(binder, value);
        let shape = self.expr(value.let_block_value().unwrap_or(value), reach);
        let slot = self.shapes().open(&binder.ty);
        self.flows().flow(&shape, &slot, reach);
        self.flows().bind_let(&slot, reach);
        self.locals.bind(binder, &slot);
    }
}

impl<'a> SlotSearch<'a> for FunctionSlotSearch<'a> {
    fn expr(&mut self, expr: &TypedExpr, reach: TypeReach) -> Type {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, expr),
            TypedExprKind::Fn(lambda) => self.closure(lambda, expr),
            TypedExprKind::Control(control) => self.control(control, expr, reach),
            _ if let Some(holder) = HolderSlots::new(self).built(expr, reach) => holder,
            _ if let Some(call) = PassedCall::of(expr) => self.call(&call, expr, reach),
            _ => self.part_of(expr),
        }
    }

    fn callees(&self) -> CalleeSlots<'a> {
        CalleeSlots::new(self.planned)
    }

    fn shapes(&mut self) -> SlotShapes<'_> {
        SlotShapes::new(&mut self.slots)
    }

    fn flows(&mut self) -> SlotFlows<'_> {
        SlotFlows::new(&mut self.slots)
    }
}
