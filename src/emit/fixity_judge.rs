use super::bound_literal::BoundLiteral;
use super::called_templates::CalledTemplates;
use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::declared_payloads::DeclaredPayloads;
use super::fixity::Fixity;
use super::generic_callees::GenericCallees;
use super::global_fixity::GlobalFixity;
use super::instantiation_ledger::InstantiationLedger;
use super::open_literals::OpenLiterals;
use super::rust_fallback::RustFallback;
use super::template_reading::TemplateReading;
use super::type_context::TypeContext;
use super::type_flow::TypeFlow;
use super::typing_effect::TypingEffect;
use super::untyped_locals::UntypedLocals;
use crate::core::{BindingId, FieldLabel, Literal};
use crate::types::{
    PassedCall, Type, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub(super) struct FixityJudge<'a> {
    callees: &'a GenericCallees<'a>,
    open_literals: &'a OpenLiterals,
    untyped_locals: UntypedLocals,
}

impl<'a> FixityJudge<'a> {
    pub(super) fn new(
        callees: &'a GenericCallees<'a>,
        open_literals: &'a OpenLiterals,
        untyped_locals: UntypedLocals,
    ) -> Self {
        Self {
            callees,
            open_literals,
            untyped_locals,
        }
    }

    pub(super) fn untyped_locals_mut(&mut self) -> &mut UntypedLocals {
        &mut self.untyped_locals
    }

    pub(super) fn receive(&mut self, effect: &TypingEffect) {
        if let TypingEffect::Leaf(value, need) = effect
            && let TypedExprKind::Leaf(TypedLeaf::Local(local)) = value.kind
        {
            self.untyped_locals.receive(local, need.settling());
        }
    }

    pub(super) fn all(&self, values: &[&TypedExpr], ledger: &InstantiationLedger) -> Vec<Fixity> {
        (values.iter())
            .map(|value| self.judge(value, ledger))
            .collect()
    }

    pub(super) fn template_arguments(
        &self,
        arguments: &[TypedArgument],
        ledger: &InstantiationLedger,
    ) -> Vec<Fixity> {
        let context = BoundLiteral::shared_argument_context(arguments);
        (arguments.iter().map(|argument| &argument.value))
            .map(
                |value| match BoundLiteral::template_argument_context(value, context) {
                    TypeContext::Unknown => Fixity::Evident,
                    TypeContext::Known => self.judge(value, ledger),
                },
            )
            .collect()
    }

    pub(super) fn judge(&self, value: &TypedExpr, ledger: &InstantiationLedger) -> Fixity {
        match &value.kind {
            TypedExprKind::Leaf(_) if self.open_literals.contains(value) => Fixity::Evident,
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, &value.ty, ledger),
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, ledger),
            TypedExprKind::Control(control) => (BoundLiteral::of(value)).map_or_else(
                || self.control(control, ledger),
                |literal| self.judge(literal, ledger),
            ),
            _ => self.composition(value, ledger),
        }
    }

    fn composition(&self, value: &TypedExpr, ledger: &InstantiationLedger) -> Fixity {
        match &value.kind {
            TypedExprKind::Borrow(_, inner)
            | TypedExprKind::Deref(inner)
            | TypedExprKind::Try { value: inner, .. } => self.judge(inner, ledger),
            TypedExprKind::Assoc(value, _, item) => {
                (self.judge(value, ledger)).min(self.judge(item, ledger))
            }
            TypedExprKind::Variant(binding, payloads, order) => {
                let declared = DeclaredPayloads::of_variant(self.callees.program(), *binding);
                self.built(&declared, &order.in_field_order(payloads), ledger)
            }
            TypedExprKind::Struct(TypedStructExpr::New(binding, fields)) => {
                let declared =
                    DeclaredPayloads::of_struct(self.callees.program(), *binding, fields);
                let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
                self.built(&declared, &values, ledger)
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.field(owner, label, ledger)
            }
            TypedExprKind::Recur(_) => Fixity::Unfixed,
            _ => PassedCall::of(value)
                .map_or(Fixity::Evident, |call| self.call(value, &call, ledger)),
        }
    }

    fn leaf(&self, leaf: &TypedLeaf, ty: &Type, ledger: &InstantiationLedger) -> Fixity {
        match leaf {
            TypedLeaf::Literal(Literal::Number(number)) if !RustFallback::gives(number, ty) => {
                Fixity::Literal
            }
            TypedLeaf::Literal(Literal::Number(_)) => Fixity::FallbackLiteral,
            TypedLeaf::Local(local) => self.local(*local, ledger),
            TypedLeaf::Global(binding) => GlobalFixity::new(self.callees).of(*binding, ty),
            TypedLeaf::Rust(template) if !GlobalFixity::shows_its_type(&template.template) => {
                Fixity::Unfixed
            }
            _ => Fixity::Evident,
        }
    }

    fn local(&self, local: BindingId, ledger: &InstantiationLedger) -> Fixity {
        let fixities = [
            ledger.sources().fixity_of(local),
            self.untyped_locals.fixity_of(local),
        ];
        (fixities.into_iter().flatten().min()).unwrap_or(Fixity::Evident)
    }

    fn block(&self, block: &TypedBlock, ledger: &InstantiationLedger) -> Fixity {
        match block.items.last() {
            Some(TypedBodyItem::Expr(tail)) => self.judge(tail, ledger),
            _ => Fixity::Evident,
        }
    }

    fn control(&self, control: &TypedControl, ledger: &InstantiationLedger) -> Fixity {
        match control {
            TypedControl::Block(block) => self.block(block, ledger),
            TypedControl::If(_, then, otherwise) => {
                (self.judge(then, ledger)).min(self.judge(otherwise, ledger))
            }
            TypedControl::Match(matched) => (matched.arms.iter())
                .map(|arm| self.block(&arm.body, ledger))
                .min()
                .unwrap_or(Fixity::Unfixed),
        }
    }

    fn built(
        &self,
        declared: &DeclaredPayloads,
        values: &[&TypedExpr],
        ledger: &InstantiationLedger,
    ) -> Fixity {
        TypeFlow::new(Some(&declared.positions()), self.all(values, ledger)).result_fixity()
    }

    fn field(&self, owner: &TypedExpr, label: &FieldLabel, ledger: &InstantiationLedger) -> Fixity {
        let is_generic = DeclaredPayloads::of_field(self.callees.program(), &owner.ty, label)
            .is_some_and(|field| field.mention_a_generic());
        if is_generic {
            self.judge(owner, ledger)
        } else {
            Fixity::Evident
        }
    }

    fn call(&self, value: &TypedExpr, call: &PassedCall, ledger: &InstantiationLedger) -> Fixity {
        let definition = CalleeDefinitions::new(self.callees.plan()).of(call.callee);
        if matches!(definition, CalleeDefinition::Template { .. }) {
            return self.template_call(value, call, ledger);
        }
        let callee = self.judge(call.callee, ledger);
        if matches!(
            callee,
            Fixity::FallbackLiteral | Fixity::Derived | Fixity::OpenCall
        ) {
            return callee;
        }
        let values: Vec<&TypedExpr> = call.arguments.iter().map(|each| &each.value).collect();
        self.passed(call.callee, self.all(&values, ledger))
    }

    fn template_call(
        &self,
        value: &TypedExpr,
        call: &PassedCall,
        ledger: &InstantiationLedger,
    ) -> Fixity {
        let templates = CalledTemplates::new(self.callees.program(), self.callees.plan());
        let Some(template) = templates.of(call.callee) else {
            return Fixity::Evident;
        };
        if GlobalFixity::shows_its_type(&template.template) {
            return Fixity::Evident;
        }
        let arguments = self.template_arguments(call.arguments, ledger);
        match TemplateReading::of(&template.template) {
            TemplateReading::Unknown | TemplateReading::ResolvedReceiver(_) => Fixity::Unfixed,
            TemplateReading::Operands | TemplateReading::ResolvedOperand
                if ledger.sources().hold_an_open_local(value) =>
            {
                self.passed(call.callee, vec![Fixity::Derived; arguments.len()])
            }
            TemplateReading::Operands | TemplateReading::ResolvedOperand => {
                self.operation(call.callee, arguments)
            }
            TemplateReading::Components
            | TemplateReading::ReceiverAndComponents
            | TemplateReading::IndexedComponents => self.passed(call.callee, arguments),
        }
    }

    fn operation(&self, callee: &TypedExpr, operands: Vec<Fixity>) -> Fixity {
        let are_literals = (operands.iter()).all(|operand| *operand == Fixity::FallbackLiteral);
        match self.passed(callee, operands) {
            Fixity::FallbackLiteral if !are_literals => Fixity::Evident,
            Fixity::OpenCall => Fixity::Evident,
            fixity => fixity,
        }
    }

    fn passed(&self, callee: &TypedExpr, arguments: Vec<Fixity>) -> Fixity {
        self.callees.with_positions(callee, |positions| {
            TypeFlow::new(positions, arguments).result_fixity()
        })
    }
}
