use super::closure_hold::ClosureHold;
use super::declared_holders::DeclaredHolders;
use super::held_closures::HeldClosures;
use super::local_holds::LocalHolds;
use super::passed_closures::PassedClosures;
use super::plan::EmitPlan;
use crate::core::{BindingId, FieldLabel};
use crate::ownership::Subtree;
use crate::types::{
    ReturnedValues, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedPattern,
    TypedProgram, TypedStructExpr,
};

pub(super) struct ClosureHolds<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    holders: DeclaredHolders<'a>,
    locals: LocalHolds<'a>,
}

impl<'a> ClosureHolds<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            holders: DeclaredHolders::new(program),
            locals: LocalHolds::new(program),
        }
    }

    pub(super) fn record(&mut self, local: BindingId, held: HeldClosures) {
        self.locals.record(local, held);
    }

    pub(super) fn record_pattern(&mut self, pattern: &TypedPattern, held: &HeldClosures) {
        self.locals.record_pattern(pattern, held);
    }

    pub(super) fn of(&self, value: &TypedExpr) -> HeldClosures {
        let unknown = HeldClosures::all(&value.ty, ClosureHold::Unknown);
        if !value.ty.holds_function() {
            return unknown;
        }
        (ReturnedValues::new(self.program).of_value(value))
            .into_iter()
            .fold(unknown, |held, chosen| {
                held.joined(self.of_chosen(chosen).marked())
            })
    }

    fn of_chosen(&self, value: &TypedExpr) -> HeldClosures {
        match &value.kind {
            TypedExprKind::Fn(_) => HeldClosures::all(&value.ty, Self::of_closure(value)),
            TypedExprKind::Leaf(leaf) => self.of_leaf(leaf, &value.ty),
            TypedExprKind::Call(callee, arguments) => self.of_called(callee, arguments),
            TypedExprKind::Variant(variant, payloads, _) => self.of_variant(*variant, payloads),
            TypedExprKind::Struct(built) => self.of_struct(built),
            _ => self.of_existing(value),
        }
    }

    fn of_called(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> HeldClosures {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(_)) => self.of_inline_call(&callee.ty, arguments),
            _ => self.of_call(callee, arguments).taken_out(),
        }
    }

    fn of_existing(&self, value: &TypedExpr) -> HeldClosures {
        match &value.kind {
            TypedExprKind::Borrow(_, inner) => self.of(inner).borrowed(),
            TypedExprKind::Deref(inner) => self.of(inner),
            TypedExprKind::Assoc(base, ..) => self.of(base).moved_whole(),
            _ => HeldClosures::all(&value.ty, ClosureHold::Unknown),
        }
    }

    fn of_closure(closure: &TypedExpr) -> ClosureHold {
        match Subtree::first_capture(closure) {
            Some(_) => ClosureHold::Settled,
            None => ClosureHold::Coercible,
        }
    }

    fn of_leaf(&self, leaf: &TypedLeaf, ty: &Type) -> HeldClosures {
        match (leaf, ty) {
            (TypedLeaf::Local(local), _) => self.locals.of(*local, ty),
            (_, Type::Function(..)) => HeldClosures::all(ty, ClosureHold::Coercible),
            _ => HeldClosures::all(ty, ClosureHold::Unknown),
        }
    }

    fn of_struct(&self, built: &TypedStructExpr) -> HeldClosures {
        match built {
            TypedStructExpr::New(owner, fields) => self.of_new(*owner, fields),
            TypedStructExpr::Update(_, base, _) => self.of(base).moved_whole(),
            TypedStructExpr::Field(owner, label) => self.of_field(owner, label).taken_out(),
        }
    }

    fn of_inline_call(&self, called: &Type, arguments: &[TypedArgument]) -> HeldClosures {
        let Type::Function(_, parameters, result) = called else {
            unreachable!("a called template has a function type");
        };
        let unknown = HeldClosures::all(result, ClosureHold::Unknown);
        (arguments.iter().zip(parameters)).fold(unknown, |held, (argument, parameter)| {
            let passed = PassedClosures::new(parameter, self.of(&argument.value));
            held.joined(&passed.wherever_named_in(result))
        })
    }

    fn of_call(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> HeldClosures {
        let Some(Type::Function(_, parameters, result)) = self.signature(callee) else {
            return HeldClosures::all(&Type::unit(), ClosureHold::Unknown);
        };
        let passed = (arguments.iter().zip(parameters).enumerate()).flat_map(
            |(position, (argument, parameter))| {
                let held = self.of_argument(callee, position, &argument.value);
                let returned = self.returned_by(&argument.value, parameter);
                (returned.into_iter()).chain([PassedClosures::new(parameter, held)])
            },
        );
        let result = HeldClosures::all(result, self.of_result(callee, arguments));
        Self::built(&result, passed)
    }

    fn of_result(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> ClosureHold {
        let captures =
            (arguments.iter()).any(|argument| Subtree::first_capture(&argument.value).is_some());
        if captures || !self.program.template_borrows.is_template(callee) {
            ClosureHold::Settled
        } else {
            ClosureHold::Unknown
        }
    }

    fn signature(&self, callee: &TypedExpr) -> Option<&Type> {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = &callee.kind else {
            return None;
        };
        Some(&self.plan.definition(*function)?.scheme.body)
    }

    fn of_argument(&self, callee: &TypedExpr, position: usize, value: &TypedExpr) -> HeldClosures {
        let held = self.of(value);
        if self.program.template_borrows.receives(callee, position) {
            held.moved_whole()
        } else {
            held
        }
    }

    fn returned_by<'t>(
        &self,
        argument: &TypedExpr,
        parameter: &'t Type,
    ) -> Option<PassedClosures<'t>> {
        let Type::Function(_, _, declared) = parameter else {
            return None;
        };
        let TypedExprKind::Fn(lambda) = &argument.kind else {
            return None;
        };
        let returned = self.of(lambda.body.tail()?);
        Some(PassedClosures::new(declared, returned))
    }

    fn of_variant(&self, variant: BindingId, payloads: &[TypedExpr]) -> HeldClosures {
        let (holder, declared) = self.holders.variant(variant);
        let parts = (declared.into_iter().zip(payloads))
            .map(|(declared, payload)| PassedClosures::new(declared, self.of(payload)));
        Self::built(&holder, parts)
    }

    fn of_new(&self, owner: BindingId, fields: &[(FieldLabel, TypedExpr)]) -> HeldClosures {
        let definition = self.holders.structure(owner);
        let parts = fields.iter().filter_map(|(label, field)| {
            let declared = definition.field(&label.name)?;
            Some(PassedClosures::new(declared, self.of(field)))
        });
        Self::built(&DeclaredHolders::generic(owner, &definition.params), parts)
    }

    fn of_field(&self, owner: &TypedExpr, label: &FieldLabel) -> HeldClosures {
        let held = self.of(owner).moved_whole();
        let field = (self.holders.field_of(label, held.marked())).unwrap_or_else(Type::unit);
        HeldClosures::in_parts_of(&field, &field)
    }

    fn built<'t>(
        holder: &HeldClosures,
        parts: impl Iterator<Item = PassedClosures<'t>>,
    ) -> HeldClosures {
        parts.fold(holder.clone(), |built, part| {
            built.joined(&part.reaching(holder))
        })
    }
}
