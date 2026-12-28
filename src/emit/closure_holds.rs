use super::associated_item::AssociatedItem;
use super::closure_hold::ClosureHold;
use super::held_arguments::HeldArguments;
use super::held_closures::HeldClosures;
use super::local_holds::LocalHolds;
use super::plan::EmitPlan;
use crate::core::{BindingId, FieldLabel};
use crate::ownership::Subtree;
use crate::types::{
    AccessPath, CalledOperands, DeclaredHolders, ReturnedValues, Type, TypedArgument, TypedExpr,
    TypedExprKind, TypedLeaf, TypedPattern, TypedProgram, TypedStructExpr,
};

pub(super) struct ClosureHolds<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    holders: DeclaredHolders<'a>,
    locals: LocalHolds<'a>,
}

impl<'a> ClosureHolds<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        let holders = DeclaredHolders::new(program.declarations.types(), &program.bindings);
        Self {
            program,
            plan,
            holders,
            locals: LocalHolds::new(program, holders),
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
            .fold(unknown, |held, chosen| held.joined(&self.of_chosen(chosen)))
    }

    fn of_chosen(&self, value: &TypedExpr) -> HeldClosures {
        match &value.kind {
            TypedExprKind::Fn(_) => HeldClosures::all(&value.ty, Self::of_closure(value)),
            TypedExprKind::Leaf(leaf) => self.of_leaf(leaf, &value.ty),
            TypedExprKind::Call(callee, arguments) => self.of_call(callee, arguments).taken_out(),
            TypedExprKind::Variant(variant, payloads, order) => {
                self.of_variant(*variant, &order.in_field_order(payloads))
            }
            TypedExprKind::Struct(built) => self.of_struct(built),
            _ => self.of_existing(value),
        }
    }

    fn of_existing(&self, value: &TypedExpr) -> HeldClosures {
        match &value.kind {
            TypedExprKind::Borrow(_, inner) => self.of(inner).borrowed(),
            TypedExprKind::Deref(inner) => self.of(inner),
            TypedExprKind::Assoc(base, path, item) => self.of_assoc(base, path, item),
            TypedExprKind::Try { value, .. } => self.of_tried(value),
            TypedExprKind::Leaf(_)
            | TypedExprKind::Fn(_)
            | TypedExprKind::Call(..)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Struct(_)
            | TypedExprKind::Recur(_)
            | TypedExprKind::Infer(_)
            | TypedExprKind::Control(_)
            | TypedExprKind::Assign(_)
            | TypedExprKind::TraitObject(..) => HeldClosures::all(&value.ty, ClosureHold::Unknown),
        }
    }

    fn of_assoc(
        &self,
        base: &TypedExpr,
        path: &AccessPath<TypedExpr>,
        item: &TypedExpr,
    ) -> HeldClosures {
        let item = AssociatedItem::new(self.holders, self.of(item));
        self.of(base).joined(&item.held_along(path)).borrowed()
    }

    fn of_tried(&self, tried: &TypedExpr) -> HeldClosures {
        let holder = self.of(tried).moved_whole();
        (holder.parts().first().cloned()).map_or(HeldClosures::None, HeldClosures::taken_out)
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

    fn of_call(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> HeldClosures {
        let Some(Type::Function(_, parameters, result)) = self.signature(callee) else {
            return HeldClosures::None;
        };
        let mut passed = HeldArguments::default();
        for (position, (argument, parameter)) in arguments.iter().zip(parameters).enumerate() {
            passed.bind(
                parameter,
                &self.of_argument(callee, position, &argument.value),
            );
            self.bind_returned(&mut passed, &argument.value, parameter);
        }
        HeldClosures::all(result, self.of_result(callee, arguments))
            .joined(&passed.reaching(result))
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
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                Some(&self.plan.definition(*function)?.scheme.body)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                let templates = self.program.template_borrows.inline();
                Some(&templates.carried_scheme(template)?.body)
            }
            _ => None,
        }
    }

    fn of_argument(&self, callee: &TypedExpr, position: usize, value: &TypedExpr) -> HeldClosures {
        let held = self.of(value);
        let operands = CalledOperands::new(&self.program.template_borrows);
        if operands.receives(callee, position) {
            held.moved_whole()
        } else {
            held
        }
    }

    fn bind_returned(&self, passed: &mut HeldArguments, argument: &TypedExpr, parameter: &Type) {
        if let Type::Function(_, _, declared) = parameter
            && let TypedExprKind::Fn(lambda) = &argument.kind
            && let Some(returned) = lambda.body.tail()
        {
            passed.bind(declared, &self.of(returned));
        }
    }

    fn of_variant(&self, variant: BindingId, payloads: &[&TypedExpr]) -> HeldClosures {
        let Some(declared) = self.holders.payloads(variant) else {
            return HeldClosures::None;
        };
        let mut held = HeldArguments::default();
        for (part, payload) in declared.types().iter().zip(payloads) {
            held.bind(part, &self.of(payload));
        }
        held.reaching(&declared.holder())
    }

    fn of_new(&self, owner: BindingId, fields: &[(FieldLabel, TypedExpr)]) -> HeldClosures {
        let Some(structure) = self.holders.fields(owner) else {
            return HeldClosures::None;
        };
        let mut held = HeldArguments::default();
        for (label, field) in fields {
            let declared = self.holders.field(owner, label);
            for part in declared.iter().flat_map(|declared| declared.types()) {
                held.bind(part, &self.of(field));
            }
        }
        held.reaching(&structure.holder())
    }

    fn of_field(&self, owner: &TypedExpr, label: &FieldLabel) -> HeldClosures {
        let Type::Named(holder, _) = owner.ty.referent() else {
            return HeldClosures::None;
        };
        (self.holders.field(*holder, label))
            .and_then(|declared| {
                HeldArguments::parts_of(&declared, &self.of(owner).moved_whole()).pop()
            })
            .unwrap_or(HeldClosures::None)
    }
}
