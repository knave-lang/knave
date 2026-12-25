use super::bound_literal::BoundLiteral;
use super::called_templates::CalledTemplates;
use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::declared_payloads::DeclaredPayloads;
use super::fixity::Fixity;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::global_fixity::GlobalFixity;
use super::literal_locals::LiteralLocals;
use super::open_literals::OpenLiterals;
use super::rust_fallback::RustFallback;
use super::template_reading::TemplateReading;
use super::type_context::TypeContext;
use super::type_flow::TypeFlow;
use super::waiting_locals::WaitingLocals;
use crate::core::{FieldLabel, Literal};
use crate::types::{
    PassedCall, Type, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub(super) struct FixityJudge<'a> {
    callees: &'a GenericCallees<'a>,
    open_literals: &'a OpenLiterals,
    literal_locals: LiteralLocals,
}

impl<'a> FixityJudge<'a> {
    pub(super) fn new(
        callees: &'a GenericCallees<'a>,
        open_literals: &'a OpenLiterals,
        literal_locals: LiteralLocals,
    ) -> Self {
        Self {
            callees,
            open_literals,
            literal_locals,
        }
    }

    pub(super) fn literal_locals_mut(&mut self) -> &mut LiteralLocals {
        &mut self.literal_locals
    }

    pub(super) fn all(&self, values: &[&TypedExpr], waiting: &WaitingLocals) -> Vec<Fixity> {
        (values.iter())
            .map(|value| self.judge(value, waiting))
            .collect()
    }

    pub(super) fn template_arguments(
        &self,
        arguments: &[TypedArgument],
        waiting: &WaitingLocals,
    ) -> Vec<Fixity> {
        let context = BoundLiteral::shared_argument_context(arguments);
        (arguments.iter().map(|argument| &argument.value))
            .map(
                |value| match BoundLiteral::template_argument_context(value, context) {
                    TypeContext::Unknown => Fixity::Evident,
                    TypeContext::Known => self.judge(value, waiting),
                },
            )
            .collect()
    }

    fn judge(&self, value: &TypedExpr, waiting: &WaitingLocals) -> Fixity {
        let fixity = self.kind(value, waiting);
        if fixity == Fixity::Evident && waiting.are_mentioned_in(value) {
            Fixity::Derived
        } else {
            fixity
        }
    }

    fn kind(&self, value: &TypedExpr, waiting: &WaitingLocals) -> Fixity {
        match &value.kind {
            TypedExprKind::Leaf(_) if self.open_literals.contains(value) => Fixity::Evident,
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, &value.ty, waiting),
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, waiting),
            TypedExprKind::Control(control) => (BoundLiteral::of(value)).map_or_else(
                || self.control(control, waiting),
                |literal| self.kind(literal, waiting),
            ),
            _ => self.composition(value, waiting),
        }
    }

    fn composition(&self, value: &TypedExpr, waiting: &WaitingLocals) -> Fixity {
        match &value.kind {
            TypedExprKind::Borrow(_, inner)
            | TypedExprKind::Deref(inner)
            | TypedExprKind::Try { value: inner, .. } => self.kind(inner, waiting),
            TypedExprKind::Assoc(value, _, item) => {
                (self.kind(value, waiting)).min(self.kind(item, waiting))
            }
            TypedExprKind::Variant(binding, payloads, order) => {
                let declared = DeclaredPayloads::of_variant(self.callees.program(), *binding);
                self.built(&declared, &order.in_field_order(payloads), waiting)
            }
            TypedExprKind::Struct(TypedStructExpr::New(binding, fields)) => {
                let declared =
                    DeclaredPayloads::of_struct(self.callees.program(), *binding, fields);
                let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
                self.built(&declared, &values, waiting)
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.field(owner, label, waiting)
            }
            TypedExprKind::Recur(_) => Fixity::Unfixed,
            _ => PassedCall::of(value).map_or(Fixity::Evident, |call| self.call(&call, waiting)),
        }
    }

    fn leaf(&self, leaf: &TypedLeaf, ty: &Type, waiting: &WaitingLocals) -> Fixity {
        match leaf {
            TypedLeaf::Literal(Literal::Number(number)) if !RustFallback::gives(number, ty) => {
                Fixity::Literal
            }
            TypedLeaf::Literal(Literal::Number(_)) => Fixity::FallbackLiteral,
            TypedLeaf::Local(local) if self.literal_locals.contain(*local) => {
                Fixity::FallbackLiteral
            }
            TypedLeaf::Local(local) if waiting.is_waiting(*local) => Fixity::OpenCall,
            TypedLeaf::Global(binding) => GlobalFixity::new(self.callees).of(*binding, ty),
            TypedLeaf::Rust(template) if !GlobalFixity::shows_its_type(&template.template) => {
                Fixity::Unfixed
            }
            _ => Fixity::Evident,
        }
    }

    fn block(&self, block: &TypedBlock, waiting: &WaitingLocals) -> Fixity {
        match block.items.last() {
            Some(TypedBodyItem::Expr(tail)) => self.kind(tail, waiting),
            _ => Fixity::Evident,
        }
    }

    fn control(&self, control: &TypedControl, waiting: &WaitingLocals) -> Fixity {
        match control {
            TypedControl::Block(block) => self.block(block, waiting),
            TypedControl::If(_, then, otherwise) => {
                (self.kind(then, waiting)).min(self.kind(otherwise, waiting))
            }
            TypedControl::Match(matched) => (matched.arms.iter())
                .map(|arm| self.block(&arm.body, waiting))
                .min()
                .unwrap_or(Fixity::Unfixed),
        }
    }

    fn built(
        &self,
        declared: &DeclaredPayloads,
        values: &[&TypedExpr],
        waiting: &WaitingLocals,
    ) -> Fixity {
        let positions = GenericPositions::of_fields(declared.generics(), declared.types());
        TypeFlow::new(Some(&positions), self.all(values, waiting)).result_fixity()
    }

    fn field(&self, owner: &TypedExpr, label: &FieldLabel, waiting: &WaitingLocals) -> Fixity {
        let is_generic = DeclaredPayloads::of_field(self.callees.program(), &owner.ty, label)
            .is_some_and(|field| {
                (field.generics().iter())
                    .any(|generic| field.types().any(|declared| declared.mentions(generic.id)))
            });
        match self.kind(owner, waiting) {
            Fixity::FallbackLiteral if is_generic => Fixity::FallbackLiteral,
            _ => Fixity::Evident,
        }
    }

    fn call(&self, call: &PassedCall, waiting: &WaitingLocals) -> Fixity {
        let definition = CalleeDefinitions::new(self.callees.plan()).of(call.callee);
        if matches!(definition, CalleeDefinition::Template { .. }) {
            return self.template_call(call, waiting);
        }
        let callee = self.kind(call.callee, waiting);
        if matches!(callee, Fixity::OpenCall | Fixity::FallbackLiteral) {
            return callee;
        }
        let values: Vec<&TypedExpr> = call.arguments.iter().map(|each| &each.value).collect();
        self.passed(call.callee, self.all(&values, waiting))
    }

    fn template_call(&self, call: &PassedCall, waiting: &WaitingLocals) -> Fixity {
        let plan = self.callees.plan();
        let Some(template) = CalledTemplates::new(self.callees.program(), plan).of(call.callee)
        else {
            return Fixity::Evident;
        };
        if GlobalFixity::shows_its_type(&template.template) {
            return Fixity::Evident;
        }
        let arguments = self.template_arguments(call.arguments, waiting);
        match TemplateReading::of(&template.template) {
            TemplateReading::Unknown
            | TemplateReading::ResolvedReceiver(_)
            | TemplateReading::Element => Fixity::Unfixed,
            TemplateReading::Operands | TemplateReading::ResolvedOperand => {
                self.operation(call.callee, arguments)
            }
            TemplateReading::Components | TemplateReading::ReceiverAndComponents => {
                self.passed(call.callee, arguments)
            }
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
