use super::bound_literal::BoundLiteral;
use super::called_templates::CalledTemplates;
use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::declared_payloads::DeclaredPayloads;
use super::fixed_result_call::FixedResultCall;
use super::fixity::Fixity;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::open_literals::OpenLiterals;
use super::rust_fallback::RustFallback;
use super::template_reading::TemplateReading;
use super::type_context::TypeContext;
use super::type_flow::TypeFlow;
use super::waiting_locals::WaitingLocals;
use crate::core::{BindingId, Literal, ParsedTemplate};
use crate::types::{
    PassedCall, Type, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub(super) struct FixityJudge<'a> {
    callees: &'a GenericCallees<'a>,
    open_literals: &'a OpenLiterals,
}

impl<'a> FixityJudge<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>, open_literals: &'a OpenLiterals) -> Self {
        Self {
            callees,
            open_literals,
        }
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
            TypedExprKind::Recur(_) => Fixity::Unfixed,
            _ => PassedCall::of(value).map_or(Fixity::Evident, |call| self.call(&call, waiting)),
        }
    }

    fn leaf(&self, leaf: &TypedLeaf, ty: &Type, waiting: &WaitingLocals) -> Fixity {
        match leaf {
            TypedLeaf::Literal(Literal::Number(number)) if !RustFallback::gives(number, ty) => {
                Fixity::Literal
            }
            TypedLeaf::Local(local) if waiting.is_waiting(*local) => Fixity::OpenCall,
            TypedLeaf::Local(_) if matches!(ty, Type::Function(..)) => Fixity::Unfixed,
            TypedLeaf::Global(binding) => self.global(*binding, ty),
            TypedLeaf::Rust(template) if !Self::shows_its_type(&template.template) => {
                Fixity::Unfixed
            }
            _ => Fixity::Evident,
        }
    }

    fn global(&self, binding: BindingId, ty: &Type) -> Fixity {
        if self.callees.result_only().get(binding).is_some() {
            Fixity::OpenCall
        } else if self.declares_type_parameters(binding) || self.hides_its_type(binding, ty) {
            Fixity::Unfixed
        } else {
            Fixity::Evident
        }
    }

    fn declares_type_parameters(&self, binding: BindingId) -> bool {
        (self.callees.plan().definition(binding))
            .is_some_and(|definition| !definition.scheme.params.is_empty())
    }

    fn hides_its_type(&self, binding: BindingId, ty: &Type) -> bool {
        (CalledTemplates::new(self.callees.program(), self.callees.plan()))
            .of_definition(binding, ty)
            .is_some_and(|template| !Self::shows_its_type(&template.template))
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

    fn call(&self, call: &PassedCall, waiting: &WaitingLocals) -> Fixity {
        let definition = CalleeDefinitions::new(self.callees.plan()).of(call.callee);
        if matches!(definition, CalleeDefinition::Template { .. }) {
            return self.template_call(call, waiting);
        }
        if self.kind(call.callee, waiting) == Fixity::OpenCall {
            return Fixity::OpenCall;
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
        if Self::shows_its_type(&template.template) {
            return Fixity::Evident;
        }
        let arguments = self.template_arguments(call.arguments, waiting);
        match TemplateReading::of(&template.template) {
            TemplateReading::Unknown => Fixity::Unfixed,
            TemplateReading::Operands | TemplateReading::ResolvedOperand => {
                match self.passed(call.callee, arguments) {
                    Fixity::OpenCall => Fixity::Evident,
                    fixity => fixity,
                }
            }
            TemplateReading::Components | TemplateReading::ReceiverAndComponents => {
                self.passed(call.callee, arguments)
            }
        }
    }

    fn passed(&self, callee: &TypedExpr, arguments: Vec<Fixity>) -> Fixity {
        self.callees.with_positions(callee, |positions| {
            TypeFlow::new(positions, arguments).result_fixity()
        })
    }

    fn shows_its_type(template: &str) -> bool {
        FixedResultCall::is_whole(template)
            || ParsedTemplate::parse(template)
                .is_ok_and(|parsed| parsed.named_type_parameters().next().is_some())
    }
}
