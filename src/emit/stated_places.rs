use rustc_hash::FxHashMap;

use super::closure_reach::ClosureReach;
use super::declared_payloads::DeclaredPayloads;
use super::declared_places::DeclaredPlaces;
use super::function_types::FunctionTypes;
use super::function_values::FunctionValues;
use super::generic_callees::GenericCallees;
use super::place::Place;
use crate::core::{BindingId, FieldLabel};
use crate::source::Span;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

pub(super) struct StatedPlaces<'a> {
    callees: &'a GenericCallees<'a>,
    declared: DeclaredPlaces<'a>,
    function_types: FunctionTypes,
    spans: FxHashMap<Span, FunctionTypes>,
}

impl<'a> StatedPlaces<'a> {
    pub(super) fn written_in(
        callees: &'a GenericCallees<'a>,
        value: &TypedExpr,
    ) -> FxHashMap<Span, FunctionTypes> {
        let mut search = Self {
            callees,
            declared: DeclaredPlaces::new(callees),
            function_types: FunctionTypes::Inferred,
            spans: FxHashMap::default(),
        };
        search.definition(value);
        search.spans
    }

    fn definition(&mut self, value: &TypedExpr) {
        if let TypedExprKind::Fn(lambda) = &value.kind
            && !FunctionValues::new(self.callees.plan()).arise_in(lambda)
        {
            self.function_types = FunctionTypes::Spelled;
        }
        match &value.kind {
            TypedExprKind::Fn(lambda) if Self::returns_a_function(value) => {
                self.lambda(lambda, Place::Opaque);
            }
            _ => self.expr(value, Place::Stated),
        }
    }

    fn returns_a_function(function: &TypedExpr) -> bool {
        matches!(&function.ty, Type::Function(_, _, result) if result.holds_function())
    }

    fn expr(&mut self, expr: &TypedExpr, place: Place) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                self.function(*function, expr, place)
            }
            TypedExprKind::Leaf(_) => {}
            TypedExprKind::Fn(lambda) => self.lambda(lambda, place),
            TypedExprKind::Control(control) => self.control(control, place),
            TypedExprKind::Struct(structure) => self.structure(structure),
            _ => self.parts(expr, place),
        }
    }

    fn parts(&mut self, expr: &TypedExpr, place: Place) {
        match &expr.kind {
            TypedExprKind::Variant(binding, payloads, order) => {
                let declared = DeclaredPayloads::of_variant(self.callees.program(), *binding);
                self.payloads(&declared, &order.in_field_order(payloads));
            }
            TypedExprKind::Borrow(_, value) => {
                let place = self.behind_a_borrow(value, place);
                self.expr(value, place);
            }
            TypedExprKind::Recur(arguments) => {
                (arguments.iter()).for_each(|argument| self.argument(argument, Place::Stated))
            }
            _ if let Some(call) = PassedCall::of(expr) => self.call(expr, &call, place),
            _ => self.open(expr.children()),
        }
    }

    fn open(&mut self, values: Vec<&TypedExpr>) {
        for value in values {
            self.expr(value, Place::Open);
        }
    }

    fn function(&mut self, function: BindingId, expr: &TypedExpr, place: Place) {
        let Some(parameters) = self.callees.result_only().get(function) else {
            return;
        };
        let states = match place {
            Place::Stated => true,
            Place::Coerced => !parameters.are_the_whole_result(),
            Place::Opaque => !parameters.hold_a_function(&expr.ty),
            Place::Open => false,
        };
        if !states {
            self.spans.insert(expr.span, self.function_types);
        }
    }

    fn lambda(&mut self, lambda: &TypedLambda, place: Place) {
        self.declared.declare_parameters(lambda);
        self.block(&lambda.body, place);
    }

    fn behind_a_borrow(&self, value: &TypedExpr, place: Place) -> Place {
        let types = self.callees.program().declarations.types();
        place.behind_a_borrow_of(&value.ty, types.rust_types())
    }

    fn call(&mut self, expr: &TypedExpr, call: &PassedCall, place: Place) {
        let result = match &call.callee.kind {
            TypedExprKind::Leaf(_) => place,
            _ => Place::Open,
        };
        self.expr(call.callee, result);
        let is_assignment = matches!(expr.kind, TypedExprKind::Assign(_));
        for (position, argument) in call.arguments.iter().enumerate() {
            let place = if is_assignment && position == 1 {
                self.declared.of_assigned(&call.arguments[0].value)
            } else {
                self.declared.of_parameter(call.callee, position)
            };
            self.argument(argument, place);
        }
    }

    fn argument(&mut self, argument: &TypedArgument, place: Place) {
        let place = match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.behind_a_borrow(&argument.value, place),
            _ => place,
        };
        self.expr(&argument.value, place);
    }

    fn control(&mut self, control: &TypedControl, place: Place) {
        match control {
            TypedControl::Block(block) => self.block(block, place),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, Place::Stated);
                self.expr(then, place);
                self.expr(otherwise, place);
            }
            TypedControl::Match(matched) => {
                let outer = self.function_types;
                if self.closure_reach().misses_the_parts_of(matched) {
                    self.function_types = FunctionTypes::Spelled;
                }
                self.expr(&matched.value, Place::Open);
                self.function_types = outer;
                for arm in &matched.arms {
                    self.block(&arm.body, place);
                }
            }
        }
    }

    fn block(&mut self, block: &TypedBlock, place: Place) {
        let tail = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.binding(binder, value, &block.items[position + 1..])
                }
                TypedBodyItem::Expr(value) if position == tail => self.expr(value, place),
                TypedBodyItem::Expr(value) => self.expr(value, Place::Open),
            }
        }
    }

    fn binding(&mut self, binder: &TypedBinder, value: &TypedExpr, later: &[TypedBodyItem]) {
        self.declared.declare_local(binder, value);
        let place = self.declared.of_let(binder, value);
        let spells = place == Place::Open
            && value.holds_written_type()
            && self.closure_reach().misses(binder.binding, later);
        let outer = self.function_types;
        if spells {
            self.function_types = FunctionTypes::Spelled;
        }
        self.expr(value.let_block_value().unwrap_or(value), place);
        self.function_types = outer;
    }

    fn closure_reach(&self) -> ClosureReach<'a> {
        ClosureReach::new(self.callees.plan())
    }

    fn structure(&mut self, structure: &TypedStructExpr) {
        match structure {
            TypedStructExpr::New(binding, fields) => self.fields(*binding, fields),
            TypedStructExpr::Update(binding, base, fields) => {
                self.expr(base, Place::Open);
                self.fields(*binding, fields);
            }
            TypedStructExpr::Field(owner, _) => self.expr(owner, Place::Open),
        }
    }

    fn fields(&mut self, structure: BindingId, fields: &[(FieldLabel, TypedExpr)]) {
        let declared = DeclaredPayloads::of_struct(self.callees.program(), structure, fields);
        let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
        self.payloads(&declared, &values);
    }

    fn payloads(&mut self, declared: &DeclaredPayloads, values: &[&TypedExpr]) {
        for (value, declared) in values.iter().zip(declared.types()) {
            self.expr(value, Place::of_declared(declared));
        }
    }
}
