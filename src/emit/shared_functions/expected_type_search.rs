use rustc_hash::{FxHashMap, FxHashSet};

use super::assemblies::Assemblies;
use super::assembly::Assembly;
use super::function_places::FunctionPlaces;
use super::untyped_positions::UntypedPositions;
use crate::core::BindingId;
use crate::emit::let_annotation::LetAnnotation;
use crate::emit::unnamed_closures::UnnamedClosures;
use crate::emit::unnamed_type::UnnamedType;
use crate::source::Span;
use crate::types::{
    GenericId, PassedCall, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr,
};

pub(super) struct ExpectedTypeSearch<'a> {
    assemblies: Assemblies<'a>,
    definition: &'a TypedExpr,
    unnamed_closures: UnnamedClosures<'a>,
    untyped_positions: UntypedPositions<'a>,
    untyped_locals: FxHashSet<BindingId>,
    recurring: Vec<BindingId>,
    cast: FxHashSet<Span>,
}

impl<'a> ExpectedTypeSearch<'a> {
    pub(super) fn new(assemblies: Assemblies<'a>, definition: &'a TypedExpr) -> Self {
        Self {
            assemblies,
            definition,
            unnamed_closures: UnnamedClosures::new(assemblies.program(), assemblies.plan())
                .within(definition),
            untyped_positions: UntypedPositions::new(&assemblies.program().templates.borrows),
            untyped_locals: FxHashSet::default(),
            recurring: Vec::new(),
            cast: FxHashSet::default(),
        }
    }

    pub(super) fn functions_to_cast(mut self, declared: &Type) -> FxHashSet<Span> {
        self.expr(self.definition, declared);
        self.cast
    }

    fn expr(&mut self, value: &TypedExpr, expected: &Type) {
        match &value.kind {
            TypedExprKind::Fn(lambda) => self.lambda(lambda, &Self::result_of(expected)),
            TypedExprKind::Control(control) => self.control(control, expected),
            _ => match (Self::root_of(value), self.assemblies.of(value)) {
                (Some(local), _) => {
                    self.untyped_locals.remove(&local);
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
            TypedExprKind::Assoc(base, _, item) => {
                let is_typed = self.gives_type(base);
                self.expr(base, &UnnamedType::placeholder());
                if is_typed {
                    self.expr(item, &item.ty);
                } else {
                    self.expr(item, &UnnamedType::placeholder());
                }
            }
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, fields)) => {
                self.expr(base, &UnnamedType::placeholder());
                for (_, field) in fields {
                    self.expr(field, &field.ty);
                }
            }
            _ => {
                for child in value.children() {
                    self.expr(child, &UnnamedType::placeholder());
                }
            }
        }
    }

    fn recurrence(&mut self, arguments: &[TypedArgument]) {
        let changed: Vec<&TypedExpr> = (self.recurring.iter().zip(arguments))
            .filter(|(parameter, argument)| !argument.passes_local(**parameter))
            .map(|(_, argument)| &argument.value)
            .collect();
        match changed.as_slice() {
            [only] => self.expr(only, &only.ty),
            _ => (changed.into_iter())
                .for_each(|value| self.expr(value, &UnnamedType::placeholder())),
        }
    }

    fn other_call(&mut self, value: &TypedExpr, call: PassedCall<'_>, expected: &Type) {
        let arguments = || call.arguments.iter().map(|argument| &argument.value);
        let takes_untyped_local = self.is_template_call(value)
            && (arguments().filter_map(Self::root_of))
                .any(|local| self.untyped_locals.contains(&local));
        for (position, argument) in arguments().enumerate() {
            if takes_untyped_local || self.untyped_positions.include(call.callee, position) {
                self.part(argument, &UnnamedType::placeholder());
            } else {
                self.part(argument, &argument.ty);
            }
        }
        self.settle_locals(value, arguments());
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
        if self.is_empty_holder(value) {
            self.untyped_locals.insert(binder.binding);
        }
        self.expr(value, &UnnamedType::placeholder());
    }

    fn is_empty_holder(&self, value: &TypedExpr) -> bool {
        self.assemblies.of(value).is_some_and(|assembly| {
            !assembly.result.holds_function()
                && (assembly.parts.iter())
                    .all(|(_, part)| !part.ty.holds_function() || self.is_empty_holder(part))
        })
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
        self.settle_locals(value, assembly.parts.iter().map(|(_, part)| *part));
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
            if self.gives_type(part) {
                for (generic, ty) in Self::known_functions(declared, &part.ty) {
                    known.entry(generic).or_insert_with(|| ty.clone());
                    known_from_parts.entry(generic).or_insert(ty);
                }
            }
        }
    }

    fn part(&mut self, part: &TypedExpr, expected: &Type) {
        if Self::root_of(part).is_none() {
            self.expr(part, expected);
        }
    }

    fn known_functions(declared: &Type, actual: &Type) -> FxHashMap<GenericId, Type> {
        let mut bound = Assembly::bound(declared.referent(), actual.referent());
        bound.retain(|_, ty| ty.holds_function());
        bound
    }

    fn gives_type(&self, part: &TypedExpr) -> bool {
        match Self::root_of(part) {
            Some(local) => !self.untyped_locals.contains(&local),
            None => !self.is_empty_holder(part),
        }
    }

    fn root_of(part: &TypedExpr) -> Option<BindingId> {
        match &part.kind {
            TypedExprKind::Borrow(_, borrowed) => Self::root_of(borrowed),
            _ => part.place_root(),
        }
    }

    fn settle_locals<'e>(
        &mut self,
        value: &TypedExpr,
        passed: impl Iterator<Item = &'e TypedExpr> + Clone,
    ) {
        let leaves_untyped = self.is_template_call(value)
            && !value.ty.holds_function()
            && !(passed.clone()).any(|part| part.ty.holds_function() && self.gives_type(part));
        if !leaves_untyped {
            for local in passed.filter_map(Self::root_of) {
                self.untyped_locals.remove(&local);
            }
        }
    }

    fn is_template_call(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| {
            (self.assemblies.program().templates.borrows).is_template(call.callee)
        })
    }
}
