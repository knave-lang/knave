use super::joining_call::JoiningCall;
use super::meeting_names::MeetingNames;
use super::placement::Placement;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::types::{
    DefinitionTable, OpaqueTypes, PassedCall, Type, TypedArgument, TypedBinder, TypedBlock,
    TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
    TypedProgram,
};

pub(super) struct MeetingValues<'a> {
    program: &'a TypedProgram,
    definitions: &'a DefinitionTable<'a>,
    aliases: &'a LetAliases<'a>,
    names: MeetingNames,
    repeated: Vec<&'a TypedLambda>,
}

impl<'a> MeetingValues<'a> {
    pub(super) fn in_value(
        definitions: &'a DefinitionTable<'a>,
        program: &'a TypedProgram,
        aliases: &'a LetAliases<'a>,
    ) -> Self {
        Self {
            program,
            definitions,
            aliases,
            names: MeetingNames::new(aliases),
            repeated: Vec::new(),
        }
    }

    pub(super) fn of(mut self, value: &'a TypedExpr) -> Self {
        while self.grows_in(value) {}
        self
    }

    pub(super) fn include(&self, closure: BindingId, ty: &Type) -> bool {
        let value = self.names.placement_of(closure);
        let results = if self.returns_opaque(ty) {
            self.names.placement_of_results(closure)
        } else {
            Placement::Alone
        };
        value.or(results) == Placement::Meeting
    }

    fn returns_opaque(&self, ty: &Type) -> bool {
        let opaque_types = OpaqueTypes::new(self.program.declarations.types().rust_types());
        matches!(ty, Type::Function(_, _, result) if opaque_types.is_opaque(result))
    }

    fn grows_in(&mut self, value: &'a TypedExpr) -> bool {
        let known = self.names.count();
        self.visit(value, Placement::Alone);
        self.names.count() > known
    }

    fn visit(&mut self, expr: &'a TypedExpr, placement: Placement) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.names.hold(*local, placement);
            }
            TypedExprKind::Leaf(_) => {}
            TypedExprKind::Fn(lambda) => self.lambda(lambda, Placement::Alone),
            TypedExprKind::Control(control) => self.control(control, placement),
            TypedExprKind::Call(callee, arguments) => {
                self.call(expr, PassedCall { callee, arguments }, placement);
            }
            TypedExprKind::Recur(arguments) => self.recur(arguments),
            _ => self.parts(expr, placement),
        }
    }

    fn parts(&mut self, expr: &'a TypedExpr, placement: Placement) {
        let part_placement = match &expr.kind {
            TypedExprKind::Assign(_) | TypedExprKind::Assoc(..) => Placement::Meeting,
            _ => placement,
        };
        for part in expr.children() {
            self.visit(part, part_placement);
        }
    }

    fn lambda(&mut self, lambda: &'a TypedLambda, tail: Placement) {
        self.repeated.push(lambda);
        self.block(&lambda.body, tail);
        self.repeated.pop();
    }

    fn block(&mut self, block: &'a TypedBlock, tail: Placement) {
        let last = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => self.bound(binder, value),
                TypedBodyItem::Expr(value) if position == last => self.visit(value, tail),
                TypedBodyItem::Expr(value) => self.visit(value, Placement::Alone),
            }
        }
    }

    fn bound(&mut self, binder: &TypedBinder, value: &'a TypedExpr) {
        let placement = self.names.placement_of(binder.binding);
        match &value.kind {
            TypedExprKind::Fn(lambda) => {
                let tail = self.names.placement_of_results(binder.binding);
                self.lambda(lambda, tail);
            }
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if !binder.annotated => {
                self.names.place(*local, placement);
            }
            _ => self.visit(value, placement),
        }
    }

    fn control(&mut self, control: &'a TypedControl, placement: Placement) {
        match control {
            TypedControl::Block(block) => self.block(block, placement),
            TypedControl::If(condition, then, otherwise) => {
                self.visit(condition, Placement::Alone);
                self.visit(then, Placement::Meeting);
                self.visit(otherwise, Placement::Meeting);
            }
            TypedControl::Match(matched) => self.matched(matched, placement),
        }
    }

    fn matched(&mut self, matched: &'a TypedMatch, placement: Placement) {
        let bound = (matched.arms.iter())
            .flat_map(|arm| arm.pattern.binders())
            .map(|binder| self.names.placement_of(binder.binding))
            .fold(Placement::Alone, Placement::or);
        self.visit(&matched.value, bound);
        let arm_placement = match matched.arms.as_slice() {
            [_] => placement,
            _ => Placement::Meeting,
        };
        for arm in &matched.arms {
            self.block(&arm.body, arm_placement);
        }
    }

    fn recur(&mut self, arguments: &'a [TypedArgument]) {
        if let Some(repeated) = self.repeated.last() {
            for parameter in &repeated.params {
                self.names.place(parameter.binding, Placement::Meeting);
            }
        }
        for argument in arguments {
            self.visit(&argument.value, Placement::Meeting);
        }
    }

    fn call(&mut self, call: &'a TypedExpr, passed: PassedCall<'a>, placement: Placement) {
        let PassedCall { callee, arguments } = passed;
        match &callee.kind {
            TypedExprKind::Fn(lambda) => {
                self.bound_arguments(lambda, arguments);
                self.lambda(lambda, placement);
            }
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => {
                self.local_call(passed, placement);
            }
            _ => {
                self.names.place_results(callee, placement);
                self.visit(callee, Placement::Alone);
                self.declared_call(call, passed, placement);
            }
        }
    }

    fn bound_arguments(&mut self, lambda: &'a TypedLambda, arguments: &'a [TypedArgument]) {
        for (parameter, argument) in lambda.params.iter().zip(arguments) {
            let placement = self.names.placement_of(parameter.binding);
            self.visit(&argument.value, placement);
        }
    }

    fn local_call(&mut self, passed: PassedCall<'a>, placement: Placement) {
        self.names.place_results(passed.callee, placement);
        for (position, argument) in passed.arguments.iter().enumerate() {
            let value = match argument.value.ty {
                Type::Function(..) => self.function_passed_to_local(passed.callee, position),
                _ => Placement::Meeting,
            };
            self.argument(&argument.value, value);
            self.callback(&argument.value, Placement::Meeting);
        }
    }

    fn function_passed_to_local(&self, callee: &'a TypedExpr, position: usize) -> Placement {
        match &self.aliases.resolve(callee).kind {
            TypedExprKind::Fn(lambda) => (lambda.params.get(position))
                .map_or(Placement::Meeting, |parameter| {
                    self.names.placement_of(parameter.binding)
                }),
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => Placement::Alone,
            _ => Placement::Meeting,
        }
    }

    fn declared_call(&mut self, call: &'a TypedExpr, passed: PassedCall<'a>, placement: Placement) {
        let Some(joining) = JoiningCall::new(self.program, self.definitions, call) else {
            return;
        };
        let result = joining.result_in(placement);
        for (position, argument) in passed.arguments.iter().enumerate() {
            self.argument(&argument.value, result.or(joining.argument(position)));
            self.callback(
                &argument.value,
                result.or(joining.callback_results(position)),
            );
        }
    }

    fn argument(&mut self, value: &'a TypedExpr, placement: Placement) {
        match value.kind {
            TypedExprKind::Fn(_) => {}
            TypedExprKind::Leaf(TypedLeaf::Local(local))
                if matches!(value.ty, Type::Function(..)) =>
            {
                self.names.place(local, placement);
            }
            _ => self.visit(value, placement),
        }
    }

    fn callback(&mut self, value: &'a TypedExpr, results: Placement) {
        match &value.kind {
            TypedExprKind::Fn(lambda) => self.lambda(lambda, results),
            TypedExprKind::Leaf(_) if matches!(value.ty, Type::Function(..)) => {
                self.names.place_results(value, results);
            }
            _ => {}
        }
    }
}
