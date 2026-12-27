mod call_slots;
mod callee_slots;
mod holder_slots;
mod local_slots;
mod part_slots;
mod slot_search;

use super::declared_slots::DeclaredSlots;
use super::found_slots::FoundSlots;
use super::function_slot::FunctionSlot;
use super::hidden_parts::HiddenParts;
use super::slot_calls::SlotCalls;
use super::slot_entry::TypeReach;
use super::slot_flows::SlotFlows;
use super::slot_shapes::SlotShapes;
use super::slot_signature::SlotSignature;
use super::slot_type::SlotType;
use super::written_places::WrittenPlaces;
use crate::core::BindingId;
use crate::emit::plan::EmitPlan;
use crate::emit::result_position::ResultPosition;
use crate::types::{
    PassedCall, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl,
    TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};
use call_slots::CallSlots;
use callee_slots::CalleeSlots;
use holder_slots::HolderSlots;
use local_slots::LocalSlots;
use slot_search::SlotSearch;

pub(in crate::emit) struct FunctionSlotSearch<'a> {
    callees: CalleeSlots<'a>,
    results: ResultPosition<'a>,
    found: FoundSlots,
    locals: LocalSlots<'a>,
    loops: Vec<Vec<Type>>,
    unnamed: usize,
}

impl<'a> FunctionSlotSearch<'a> {
    pub(in crate::emit) fn of(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        definition: &'a TypedDefinition,
    ) -> FoundSlots {
        let mut search = Self {
            callees: CalleeSlots::new(program, plan),
            results: ResultPosition::new(program),
            found: FoundSlots::default(),
            locals: LocalSlots::new(program, plan, &definition.value),
            loops: Vec::new(),
            unnamed: 0,
        };
        search.definition(definition);
        search.found
    }

    fn definition(&mut self, definition: &TypedDefinition) {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            self.stored(&definition.value);
            return;
        };
        let parameters: Vec<Type> = (lambda.params.iter())
            .map(|param| self.shapes().holding(&param.ty, SlotType::Captured))
            .collect();
        self.bind_params(lambda, &parameters);
        if let Some(written) = self.results.result_with_written_functions(definition) {
            let result = self.looping(parameters, &lambda.body, TypeReach::Written);
            self.store(&result, written);
        } else {
            self.looping(parameters, &lambda.body, TypeReach::OpaqueResult);
        }
    }

    fn stored(&mut self, definition: &TypedExpr) {
        let value = self.expr(definition, TypeReach::Written);
        self.store(&value, &definition.ty);
    }

    fn store(&mut self, value: &Type, written: &Type) {
        let place = self.shapes().holding(written, SlotType::Pointer);
        self.flows().flow(value, &place, TypeReach::Written);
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
        self.places().write_parameters(lambda, &parameters);
        self.start_loop(&values, &parameters, TypeReach::Written);
        self.looping(parameters, &lambda.body, reach)
    }

    fn places(&mut self) -> WrittenPlaces<'_> {
        WrittenPlaces::new(&mut self.found.slots)
    }

    fn values(&mut self, arguments: &[TypedArgument], reach: TypeReach) -> Vec<Type> {
        (arguments.iter())
            .map(|argument| self.expr(&argument.value, reach))
            .collect()
    }

    fn start_loop(&mut self, values: &[Type], parameters: &[Type], reach: TypeReach) {
        for (value, parameter) in values.iter().zip(parameters) {
            self.flows().flow(value, parameter, reach);
        }
    }

    fn part_of(&mut self, expr: &TypedExpr) -> Type {
        if let TypedExprKind::Recur(arguments) = &expr.kind {
            let values = self.values(arguments, TypeReach::of_a_rebinding(arguments.len()));
            let parameters = self.loops.last().cloned().unwrap_or_default();
            let reach = TypeReach::into_a_rebinding(arguments.len());
            self.start_loop(&values, &parameters, reach);
            return self.shapes().open(&expr.ty);
        }
        let shapes: Vec<Type> = (expr.children().into_iter())
            .map(|child| self.expr(child, TypeReach::Open))
            .collect();
        match (&expr.kind, shapes.as_slice()) {
            (TypedExprKind::Borrow(..), [shape]) => Type::shared(shape.clone()),
            (TypedExprKind::Deref(_), [shape]) => shape.referent().clone(),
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
        let held = self.callees.held_by_name(name, self.unnamed);
        match &name.ty {
            Type::Function(..) => {
                let signature = self.callees().signature(name, self.shapes());
                self.shapes().function(held, signature)
            }
            _ if held == SlotType::Pointer => self.shapes().holding(&name.ty, held),
            _ => self.shapes().open(&name.ty),
        }
    }

    fn closure(&mut self, lambda: &TypedLambda, expr: &TypedExpr, reach: TypeReach) -> Type {
        let reach = reach.of_the_result_of(lambda);
        let Some(SlotSignature { parameters, .. }) =
            self.shapes()
                .signature(&expr.ty, &expr.ty, &HiddenParts::default())
        else {
            unreachable!("a closure has a function type");
        };
        self.bind_params(lambda, &parameters);
        let tail = self.looping(parameters.clone(), &lambda.body, reach);
        let result = self.returned(&expr.ty, &tail, reach);
        self.unnamed += 1;
        let held = self.callees.held_by_closure(expr, self.unnamed);
        let holder = self
            .shapes()
            .function(held, Some(SlotSignature { parameters, result }));
        self.shapes().value(holder, expr)
    }

    fn returned(&mut self, closure: &Type, tail: &Type, reach: TypeReach) -> Type {
        let Some((_, declared)) = SlotSignature::parts_of(closure) else {
            unreachable!("a closure has a function type");
        };
        let result = self.shapes().open(declared);
        if reach == TypeReach::Written {
            self.places().write(&result, declared);
        }
        self.flows().flow(tail, &result, reach);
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
                        let mut slots = DeclaredSlots::new(SlotShapes::new(&mut self.found.slots));
                        self.locals.bind_pattern(&arm.pattern, &shape, &mut slots);
                        self.block(&arm.body, reach)
                    })
                    .collect()
            }
        };
        let merged = self
            .flows()
            .merged(FunctionSlot::of_any_function(), values, reach);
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
        let reach = self.locals.let_reach(binder);
        let shape = self.expr(value.let_block_value().unwrap_or(value), reach);
        let slot = self.shapes().open(&binder.ty);
        if let Some(written) = self.locals.written_type(binder, value) {
            self.places().write(&slot, &written);
            (self.found.written_lets).push((binder.binding, slot.clone()));
        }
        self.flows().flow(&shape, &slot, reach);
        self.places().bind_let(&slot, reach);
        self.locals.bind(binder, &slot);
    }
}

impl<'a> SlotSearch<'a> for FunctionSlotSearch<'a> {
    fn expr(&mut self, expr: &TypedExpr, reach: TypeReach) -> Type {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, expr),
            TypedExprKind::Fn(lambda) => self.closure(lambda, expr, reach),
            TypedExprKind::Control(control) => self.control(control, expr, reach),
            _ if let Some(holder) = HolderSlots::new(self).built(expr, reach) => holder,
            _ if let Some(call) = PassedCall::of(expr) => self.call(&call, expr, reach),
            _ => self.part_of(expr),
        }
    }

    fn callees(&self) -> CalleeSlots<'a> {
        self.callees
    }

    fn shapes(&mut self) -> SlotShapes<'_> {
        SlotShapes::new(&mut self.found.slots)
    }

    fn calls(&mut self) -> SlotCalls<'_> {
        SlotCalls::new(&mut self.found.slots)
    }

    fn flows(&mut self) -> SlotFlows<'_> {
        SlotFlows::new(&mut self.found.slots)
    }
}
