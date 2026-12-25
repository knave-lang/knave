use super::arm_conflict::ArmConflict;
use super::arm_shapes::ArmShapes;
use super::called_shapes::CalledShapes;
use super::closure_identity::ClosureIdentity;
use super::closure_literal::ClosureLiteral;
use super::closure_shape::ClosureShape;
use super::declared_shapes::DeclaredShapes;
use super::emitted_captures::EmittedCaptures;
use super::holder_shapes::HolderShapes;
use super::lambda_results::LambdaResults;
use super::local_shapes::LocalShapes;
use super::parameter_shapes::ParameterShapes;
use crate::core::{BindingId, FieldLabel};
use crate::ownership::slots::DeclaredSlots;
use crate::types::{
    AssignmentPath, FieldOrder, Type, TypedArgument, TypedAssignment, TypedBinder, TypedBlock,
    TypedBodyItem, TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedMatch, TypedPattern, TypedPatternKind, TypedProgram, TypedStructExpr,
};

pub struct ShapeWalk<'p, 'd> {
    slots: DeclaredSlots<'p>,
    parameters: &'d ParameterShapes<'p>,
    called: CalledShapes<'p, 'd>,
    holders: HolderShapes<'p>,
    locals: LocalShapes<'p>,
    captures: EmittedCaptures<'p>,
    entered: Vec<&'p [TypedBinder]>,
    lambda_results: LambdaResults<'p>,
    conflicts: Vec<ArmConflict<'p>>,
}

impl<'p, 'd> ShapeWalk<'p, 'd> {
    pub fn new(
        program: &'p TypedProgram,
        parameters: &'d ParameterShapes<'p>,
        called: CalledShapes<'p, 'd>,
    ) -> Self {
        Self {
            slots: DeclaredSlots::new(program),
            parameters,
            called,
            holders: HolderShapes::new(program),
            locals: LocalShapes::default(),
            captures: EmittedCaptures::new(program),
            entered: Vec::new(),
            lambda_results: LambdaResults::default(),
            conflicts: Vec::new(),
        }
    }

    pub fn conflicts_in(mut self, definition: &'p TypedDefinition) -> Vec<ArmConflict<'p>> {
        self.definition(definition);
        while self.locals.take_growth() {
            self.conflicts.clear();
            self.definition(definition);
        }
        self.conflicts
    }

    fn definition(&mut self, definition: &'p TypedDefinition) {
        match &definition.value.kind {
            TypedExprKind::Fn(lambda) => {
                for parameter in &lambda.params {
                    self.locals
                        .bind(parameter, self.parameters.of_definition(parameter));
                }
                self.enter(lambda);
            }
            _ => {
                self.expr(&definition.value);
            }
        }
    }

    fn enter(&mut self, lambda: &'p TypedLambda) -> ClosureShape<'p> {
        self.entered.push(&lambda.params);
        let result = self.block(&lambda.body);
        self.entered.pop();
        result
    }

    fn block(&mut self, block: &'p TypedBlock) -> ClosureShape<'p> {
        let mut last = ClosureShape::Unknown;
        for item in &block.items {
            last = self.expr(item.expr());
            if let TypedBodyItem::Let(binder, value) = item {
                self.captures.record_let(binder, value);
                self.locals
                    .bind(binder, std::mem::replace(&mut last, ClosureShape::Unknown));
            }
        }
        last
    }

    fn expr(&mut self, expr: &'p TypedExpr) -> ClosureShape<'p> {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, &expr.ty),
            TypedExprKind::Fn(lambda) => self.literal(expr, lambda),
            TypedExprKind::Call(callee, arguments) => self.call(expr, callee, arguments),
            TypedExprKind::Infer(inner)
            | TypedExprKind::Borrow(_, inner)
            | TypedExprKind::Deref(inner) => self.expr(inner),
            TypedExprKind::Control(control) => self.control(expr, control),
            _ => self.holder(expr),
        }
    }

    fn holder(&mut self, expr: &'p TypedExpr) -> ClosureShape<'p> {
        match &expr.kind {
            TypedExprKind::Struct(value) => self.structure(value),
            TypedExprKind::Variant(variant, payloads, order) => {
                self.variant(*variant, payloads, order)
            }
            TypedExprKind::Try { value, .. } => {
                let tried = self.expr(value);
                HolderShapes::part_of_type(&value.ty, &expr.ty, &tried)
            }
            TypedExprKind::Assign(assignment) => self.assignment(assignment),
            TypedExprKind::Recur(arguments) => self.recur(arguments),
            _ => self.children(expr),
        }
    }

    fn assignment(&mut self, assignment: &'p TypedAssignment) -> ClosureShape<'p> {
        self.expr(&assignment.place().value);
        for key in assignment.keys() {
            self.expr(&key.value);
        }
        let assigned = self.expr(&assignment.value().value);
        if assignment.path == AssignmentPath::Whole
            && let Some((local, shape)) = self
                .holders
                .written_local(&assignment.place().value, assigned)
        {
            self.locals.assign(local, &shape);
        }
        ClosureShape::Unknown
    }

    fn recur(&mut self, arguments: &'p [TypedArgument]) -> ClosureShape<'p> {
        let passed = self.passed(arguments);
        let parameters = self.entered.last().copied().unwrap_or_default();
        for (parameter, shape) in parameters.iter().zip(&passed) {
            self.locals.assign(parameter.binding, shape);
        }
        ClosureShape::Unknown
    }

    fn passed(&mut self, arguments: &'p [TypedArgument]) -> Vec<ClosureShape<'p>> {
        (arguments.iter())
            .map(|argument| self.expr(&argument.value))
            .collect()
    }

    fn children(&mut self, expr: &'p TypedExpr) -> ClosureShape<'p> {
        for child in expr.children() {
            self.expr(child);
        }
        ClosureShape::Unknown
    }

    fn leaf(&self, leaf: &TypedLeaf, ty: &Type) -> ClosureShape<'p> {
        match leaf {
            TypedLeaf::Local(local) => self.locals.of(*local),
            TypedLeaf::Global(function) if matches!(ty, Type::Function(..)) => {
                ClosureShape::Function(ClosureIdentity::NamedFunction(*function))
            }
            TypedLeaf::Rust(_) if matches!(ty, Type::Function(..)) => {
                ClosureShape::Function(ClosureIdentity::PlainFunction)
            }
            _ => ClosureShape::Unknown,
        }
    }

    fn literal(&mut self, expr: &'p TypedExpr, lambda: &'p TypedLambda) -> ClosureShape<'p> {
        for parameter in &lambda.params {
            self.locals
                .bind(parameter, self.parameters.of_closure(parameter));
        }
        let result = self.enter(lambda);
        self.lambda_results.record(lambda, result);
        let literal = ClosureLiteral::new(expr, self.captures.of(expr));
        ClosureShape::Function(ClosureIdentity::Literal(literal))
    }

    fn call(
        &mut self,
        call: &'p TypedExpr,
        callee: &'p TypedExpr,
        arguments: &'p [TypedArgument],
    ) -> ClosureShape<'p> {
        self.captures.record_call(callee, arguments);
        let passed = self.passed(arguments);
        if let TypedExprKind::Fn(entered) = &callee.kind {
            for (parameter, shape) in entered.params.iter().zip(passed) {
                self.locals.bind(parameter, shape);
            }
            return self.enter(entered);
        }
        let called = self.expr(callee);
        if !call.ty.holds_function() {
            return ClosureShape::Unknown;
        }
        match called {
            ClosureShape::Function(ClosureIdentity::Literal(literal)) => {
                self.lambda_results.of(literal.closure())
            }
            called => self.called.result_of(callee, &called, &passed),
        }
    }

    fn control(&mut self, expr: &'p TypedExpr, control: &'p TypedControl) -> ClosureShape<'p> {
        let arms = match control {
            TypedControl::Block(block) => return self.block(block),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test);
                let mut arms = ArmShapes::default();
                for arm in [then, otherwise] {
                    arms.add(arm, self.expr(arm));
                }
                arms
            }
            TypedControl::Match(matched) => self.arms(matched),
        };
        arms.joined(expr).unwrap_or_else(|conflict| {
            self.conflicts.push(conflict);
            ClosureShape::Unknown
        })
    }

    fn arms(&mut self, matched: &'p TypedMatch) -> ArmShapes<'p> {
        let value = self.expr(&matched.value);
        let mut arms = ArmShapes::default();
        for arm in &matched.arms {
            self.bind_pattern(&arm.pattern, &value);
            let shape = self.block(&arm.body);
            if let Some(tail) = arm.body.tail() {
                arms.add(tail, shape);
            }
        }
        arms
    }

    fn bind_pattern(&mut self, pattern: &TypedPattern, value: &ClosureShape<'p>) {
        let (parts, slots) = match &pattern.kind {
            TypedPatternKind::Bind(binder) => return self.locals.bind_part(binder, value.clone()),
            TypedPatternKind::Variant(variant, parts) => (parts, self.slots.of_variant(*variant)),
            TypedPatternKind::Struct(owner, parts) => (parts, self.slots.of_struct(*owner)),
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => return,
        };
        let Some(declared) = slots.map(DeclaredShapes::new) else {
            return;
        };
        for (position, part) in parts.iter().enumerate() {
            self.bind_pattern(part, &declared.slot_of(value, position));
        }
    }

    fn structure(&mut self, value: &'p TypedStructExpr) -> ClosureShape<'p> {
        match value {
            TypedStructExpr::New(owner, fields) => {
                let written = self.fields(fields);
                self.holders.new_struct(*owner, written)
            }
            TypedStructExpr::Field(holder, label) => {
                let shape = self.expr(holder);
                self.holders.field(&holder.ty, label, &shape)
            }
            TypedStructExpr::Update(owner, updated, fields) => {
                let updated = self.expr(updated);
                let written = self.fields(fields);
                self.holders.updated_struct(*owner, &updated, written)
            }
        }
    }

    fn fields(
        &mut self,
        fields: &'p [(FieldLabel, TypedExpr)],
    ) -> Vec<(&'p FieldLabel, ClosureShape<'p>)> {
        (fields.iter())
            .map(|(label, value)| (label, self.expr(value)))
            .collect()
    }

    fn variant(
        &mut self,
        variant: BindingId,
        payloads: &'p [TypedExpr],
        order: &FieldOrder,
    ) -> ClosureShape<'p> {
        let held = (payloads.iter().enumerate())
            .map(|(written, payload)| (order.field_of(written), self.expr(payload)))
            .collect();
        self.holders.variant(variant, held)
    }
}
