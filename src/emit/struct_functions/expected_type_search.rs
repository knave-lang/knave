use rustc_hash::{FxHashMap, FxHashSet};

use super::assemblies::Assemblies;
use super::assembly::Assembly;
use super::function_places::FunctionPlaces;
use super::untyped_locals::UntypedLocals;
use super::untyped_positions::UntypedPositions;
use crate::core::{BindingId, FieldLabel};
use crate::emit::let_annotation::LetAnnotation;
use crate::emit::unnamed_closures::UnnamedClosures;
use crate::emit::unnamed_type::UnnamedType;
use crate::types::{
    GenericId, PassedCall, SchemeBindings, Type, TypedArgument, TypedBinder, TypedBlock,
    TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr,
};

pub(super) struct ExpectedTypeSearch<'a> {
    assemblies: Assemblies<'a>,
    definition: &'a TypedExpr,
    unnamed_closures: UnnamedClosures<'a>,
    untyped_positions: UntypedPositions<'a>,
    untyped_locals: UntypedLocals<'a>,
    recurring: Vec<BindingId>,
    cast: FxHashSet<*const TypedExpr>,
}

impl<'a> ExpectedTypeSearch<'a> {
    pub(super) fn new(assemblies: Assemblies<'a>, definition: &'a TypedExpr) -> Self {
        Self {
            assemblies,
            definition,
            unnamed_closures: UnnamedClosures::new(assemblies.program(), assemblies.plan())
                .within(definition),
            untyped_positions: UntypedPositions::new(&assemblies.program().templates.borrows),
            untyped_locals: UntypedLocals::new(assemblies),
            recurring: Vec::new(),
            cast: FxHashSet::default(),
        }
    }

    pub(super) fn functions_to_cast(mut self, declared: &Type) -> FxHashSet<*const TypedExpr> {
        self.expr(self.definition, declared);
        self.cast
    }

    fn expr(&mut self, value: &TypedExpr, expected: &Type) {
        match &value.kind {
            TypedExprKind::Fn(lambda) => self.lambda(lambda, &Self::result_of(expected)),
            TypedExprKind::Control(control) => self.control(control, expected),
            _ => match (UntypedLocals::root_of(value), self.assemblies.of(value)) {
                (Some(local), _) => {
                    self.untyped_locals.settle(local);
                }
                (None, Some(assembly)) => self.assembly(value, &assembly, expected),
                (None, None) => self.other(value, expected),
            },
        }
    }

    fn result_of(function: &Type) -> Type {
        match function.referent() {
            Type::Function(_, _, result) => result.as_ref().clone(),
            _ => UnnamedType::placeholder(),
        }
    }

    fn lambda(&mut self, lambda: &TypedLambda, expected: &Type) {
        let parameters = lambda.params.iter().map(|param| param.binding).collect();
        let outer = std::mem::replace(&mut self.recurring, parameters);
        self.block(&lambda.body, expected);
        self.recurring = outer;
    }

    fn other(&mut self, value: &TypedExpr, expected: &Type) {
        match &value.kind {
            TypedExprKind::Borrow(_, borrowed) => self.expr(borrowed, expected.referent()),
            TypedExprKind::Recur(arguments) => self.recurrence(arguments),
            _ if let Some(call) = PassedCall::of(value) => self.other_call(value, call, expected),
            TypedExprKind::Assoc(base, _, item) => self.entry(base, item),
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, fields)) => {
                self.update(base, fields);
            }
            _ => self.values_without_type(value.children()),
        }
    }

    fn entry(&mut self, base: &TypedExpr, item: &TypedExpr) {
        let is_typed = self.untyped_locals.gives_type(base);
        self.expr(base, &UnnamedType::placeholder());
        if is_typed {
            self.expr(item, &item.ty);
        } else {
            self.expr(item, &UnnamedType::placeholder());
        }
    }

    fn update(&mut self, base: &TypedExpr, fields: &[(FieldLabel, TypedExpr)]) {
        self.expr(base, &UnnamedType::placeholder());
        for (_, field) in fields {
            self.expr(field, &field.ty);
        }
    }

    fn values_without_type<'e>(&mut self, values: impl IntoIterator<Item = &'e TypedExpr>) {
        for value in values {
            self.expr(value, &UnnamedType::placeholder());
        }
    }

    fn recurrence(&mut self, arguments: &[TypedArgument]) {
        let changed: Vec<&TypedExpr> = (self.recurring.iter().zip(arguments))
            .filter(|(parameter, argument)| !argument.passes_local(**parameter))
            .map(|(_, argument)| &argument.value)
            .collect();
        match changed.as_slice() {
            [only] => self.expr(only, &only.ty),
            _ => self.values_without_type(changed),
        }
    }

    fn other_call(&mut self, value: &TypedExpr, call: PassedCall<'_>, expected: &Type) {
        let arguments = || call.arguments.iter().map(|argument| &argument.value);
        let takes_untyped_local = self.untyped_locals.reach_template_call(value, arguments());
        for (position, argument) in arguments().enumerate() {
            if takes_untyped_local || self.untyped_positions.include(call.callee, position) {
                self.part(argument, &UnnamedType::placeholder());
            } else {
                self.part(argument, &argument.ty);
            }
        }
        self.untyped_locals.settle_passed(value, arguments());
        match &call.callee.kind {
            TypedExprKind::Fn(inlined) => self.lambda(inlined, expected),
            _ => self.expr(call.callee, &UnnamedType::placeholder()),
        }
    }

    fn control(&mut self, control: &TypedControl, expected: &Type) {
        let unknown = UnnamedType::placeholder();
        match control {
            TypedControl::Block(block) => self.block(block, expected),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, &unknown);
                self.expr(then, expected);
                self.expr(otherwise, expected);
            }
            TypedControl::Match(matched) => {
                self.expr(&matched.value, &unknown);
                (matched.arms.iter()).for_each(|arm| self.block(&arm.body, expected));
            }
        }
    }

    fn block(&mut self, block: &TypedBlock, expected: &Type) {
        let tail = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => self.binding(binder, value),
                TypedBodyItem::Expr(value) if position == tail => self.expr(value, expected),
                TypedBodyItem::Expr(value) => self.expr(value, &UnnamedType::placeholder()),
            }
        }
    }

    fn binding(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        let binder = self.unnamed_closures.annotated(binder, value);
        let value = value.let_block_value().unwrap_or(value);
        if LetAnnotation::new(self.assemblies.program()).is_emitted(&binder) {
            return self.expr(value, &binder.ty);
        }
        self.untyped_locals.bind(binder.binding, value);
        self.expr(value, &UnnamedType::placeholder());
    }

    fn assembly(&mut self, value: &TypedExpr, assembly: &Assembly<'_>, expected: &Type) {
        let known = Self::known_functions(&assembly.result, expected);
        if self.assemblies.builds_shared_fields(value) {
            let mut open = Self::known_functions(&assembly.result, &value.ty);
            open.retain(|generic, _| !known.contains_key(generic));
            let places = FunctionPlaces::new(self.assemblies);
            self.cast.extend(places.functions_to_cast(assembly, open));
        }
        self.parts(value, assembly, known);
        self.untyped_locals
            .settle_passed(value, assembly.parts.iter().map(|(_, part)| *part));
    }

    fn parts(
        &mut self,
        value: &TypedExpr,
        assembly: &Assembly<'_>,
        mut known: FxHashMap<GenericId, Type>,
    ) {
        let mut known_from_parts = FxHashMap::default();
        for (position, (declared, part)) in assembly.parts.iter().enumerate() {
            let hides_result = PassedCall::of(value)
                .is_some_and(|call| self.untyped_positions.include(call.callee, position));
            let context = if hides_result {
                &known_from_parts
            } else {
                &known
            };
            self.part(part, &declared.substitute(context));
            if self.untyped_locals.gives_type(part) {
                for (generic, ty) in Self::known_functions(declared, &part.ty) {
                    known.entry(generic).or_insert_with(|| ty.clone());
                    known_from_parts.entry(generic).or_insert(ty);
                }
            }
        }
    }

    fn part(&mut self, part: &TypedExpr, expected: &Type) {
        if UntypedLocals::root_of(part).is_none() {
            self.expr(part, expected);
        }
    }

    fn known_functions(declared: &Type, actual: &Type) -> FxHashMap<GenericId, Type> {
        let mut bound = SchemeBindings::generics_bound_by(declared.referent(), actual.referent());
        bound.retain(|_, ty| ty.holds_function());
        bound
    }
}
