use rustc_hash::FxHashMap;

use super::arm_conflict::ArmConflict;
use super::arm_shapes::ArmShapes;
use super::called_shapes::CalledShapes;
use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use super::declared_shapes::DeclaredShapes;
use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::ownership::closure_results::ClosureResults;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::{
    DefinitionTable, FieldOrder, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
    TypedPattern, TypedPatternKind, TypedProgram, TypedStructExpr,
};

pub struct ShapeWalk<'p, 'd> {
    program: &'p TypedProgram,
    called: CalledShapes<'p, 'd>,
    locals: FxHashMap<BindingId, ClosureShape<'p>>,
    lambda_results: FxHashMap<LambdaAddress, ClosureShape<'p>>,
    conflicts: Vec<ArmConflict<'p>>,
}

impl<'p, 'd> ShapeWalk<'p, 'd> {
    pub fn new(
        program: &'p TypedProgram,
        definitions: &'d DefinitionTable<'p>,
        results: ClosureResults<'d>,
    ) -> Self {
        Self {
            program,
            called: CalledShapes::new(program, definitions, results),
            locals: FxHashMap::default(),
            lambda_results: FxHashMap::default(),
            conflicts: Vec::new(),
        }
    }

    pub fn conflicts_in(mut self, definition: &'p TypedDefinition) -> Vec<ArmConflict<'p>> {
        match &definition.value.kind {
            TypedExprKind::Fn(lambda) => {
                for parameter in &lambda.params {
                    self.bind(parameter, self.parameter(parameter));
                }
                self.block(&lambda.body);
            }
            _ => {
                self.expr(&definition.value);
            }
        }
        self.conflicts
    }

    fn parameter(&self, parameter: &TypedBinder) -> ClosureShape<'p> {
        match parameter.ty {
            Type::Function(..) if self.is_stored(parameter.binding) => {
                ClosureShape::Function(ClosureIdentity::PlainFunction)
            }
            Type::Function(..) => {
                ClosureShape::Function(ClosureIdentity::Parameter(parameter.binding))
            }
            _ => ClosureShape::Unknown,
        }
    }

    fn is_stored(&self, parameter: BindingId) -> bool {
        (self.program.ownership.stored_function_parameters).contains(&parameter)
    }

    fn bind(&mut self, binder: &TypedBinder, shape: ClosureShape<'p>) {
        if shape.is_known() {
            self.locals.insert(binder.binding, shape);
        }
    }

    fn block(&mut self, block: &'p TypedBlock) -> ClosureShape<'p> {
        let mut last = ClosureShape::Unknown;
        for item in &block.items {
            last = self.expr(item.expr());
            if let TypedBodyItem::Let(binder, _) = item {
                self.bind(binder, std::mem::replace(&mut last, ClosureShape::Unknown));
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
            _ => self.children(expr),
        }
    }

    fn children(&mut self, expr: &'p TypedExpr) -> ClosureShape<'p> {
        for child in expr.children() {
            self.expr(child);
        }
        ClosureShape::Unknown
    }

    fn leaf(&self, leaf: &TypedLeaf, ty: &Type) -> ClosureShape<'p> {
        match leaf {
            TypedLeaf::Local(local) => {
                (self.locals.get(local).cloned()).unwrap_or(ClosureShape::Unknown)
            }
            TypedLeaf::Global(_) | TypedLeaf::Rust(_) if matches!(ty, Type::Function(..)) => {
                ClosureShape::Function(ClosureIdentity::PlainFunction)
            }
            _ => ClosureShape::Unknown,
        }
    }

    fn literal(&mut self, expr: &'p TypedExpr, lambda: &'p TypedLambda) -> ClosureShape<'p> {
        let result = self.block(&lambda.body);
        if result.is_known() {
            self.lambda_results
                .insert(LambdaAddress::of(lambda), result);
        }
        ClosureShape::Function(ClosureIdentity::Literal(expr))
    }

    fn call(
        &mut self,
        call: &'p TypedExpr,
        callee: &'p TypedExpr,
        arguments: &'p [TypedArgument],
    ) -> ClosureShape<'p> {
        let passed: Vec<ClosureShape<'p>> = (arguments.iter())
            .map(|argument| self.expr(&argument.value))
            .collect();
        if let TypedExprKind::Fn(entered) = &callee.kind {
            for (parameter, shape) in entered.params.iter().zip(passed) {
                self.bind(parameter, shape);
            }
            return self.block(&entered.body);
        }
        let called = self.expr(callee);
        if !call.ty.holds_function() {
            return ClosureShape::Unknown;
        }
        match called {
            ClosureShape::Function(ClosureIdentity::Literal(literal)) => self.result_of(literal),
            _ => self.called.result_of(callee, &passed),
        }
    }

    fn result_of(&self, literal: &TypedExpr) -> ClosureShape<'p> {
        (literal.lambda_value())
            .and_then(|lambda| self.lambda_results.get(&LambdaAddress::of(lambda)))
            .cloned()
            .unwrap_or(ClosureShape::Unknown)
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
        let (parts, declared) = match &pattern.kind {
            TypedPatternKind::Bind(binder) => return self.bind(binder, value.clone()),
            TypedPatternKind::Variant(variant, parts) => {
                (parts, DeclaredShapes::of_variant(self.program, *variant))
            }
            TypedPatternKind::Struct(owner, parts) => {
                (parts, DeclaredShapes::of_struct(self.program, *owner))
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => return,
        };
        let Some(declared) = declared else { return };
        for (position, part) in parts.iter().enumerate() {
            self.bind_pattern(part, &declared.slot_of(value, position));
        }
    }

    fn structure(&mut self, value: &'p TypedStructExpr) -> ClosureShape<'p> {
        match value {
            TypedStructExpr::New(owner, fields) => self.new_struct(*owner, fields),
            TypedStructExpr::Field(holder, label) => {
                let shape = self.expr(holder);
                self.field(holder, label, &shape)
            }
            TypedStructExpr::Update(..) => {
                for child in value.children() {
                    self.expr(child);
                }
                ClosureShape::Unknown
            }
        }
    }

    fn new_struct(
        &mut self,
        owner: BindingId,
        fields: &'p [(FieldLabel, TypedExpr)],
    ) -> ClosureShape<'p> {
        let held: Vec<(usize, ClosureShape<'p>)> = (fields.iter())
            .filter_map(|(label, value)| {
                let shape = self.expr(value);
                Some((
                    DeclaredShapes::position_of(self.program, owner, label)?,
                    shape,
                ))
            })
            .collect();
        DeclaredShapes::of_struct(self.program, owner).map_or(ClosureShape::Unknown, |declared| {
            declared.holding(held.into_iter())
        })
    }

    fn field(
        &self,
        holder: &TypedExpr,
        label: &FieldLabel,
        shape: &ClosureShape<'p>,
    ) -> ClosureShape<'p> {
        if let FieldSpelling::Pair(position) = label.spelling {
            return shape.part_at(position);
        }
        let structs = self.program.declarations.types().structs();
        (structs.behind(&holder.ty))
            .and_then(|underlying| {
                let owner = underlying.binding;
                let position = DeclaredShapes::position_of(self.program, owner, label)?;
                Some(DeclaredShapes::of_struct(self.program, owner)?.slot_of(shape, position))
            })
            .unwrap_or(ClosureShape::Unknown)
    }

    fn variant(
        &mut self,
        variant: BindingId,
        payloads: &'p [TypedExpr],
        order: &FieldOrder,
    ) -> ClosureShape<'p> {
        let held: Vec<(usize, ClosureShape<'p>)> = (payloads.iter().enumerate())
            .map(|(written, payload)| (order.field_of(written), self.expr(payload)))
            .collect();
        DeclaredShapes::of_variant(self.program, variant)
            .map_or(ClosureShape::Unknown, |declared| {
                declared.holding(held.into_iter())
            })
    }
}
