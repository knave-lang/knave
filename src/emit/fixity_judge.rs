use super::bound_literal::BoundLiteral;
use super::called_templates::CalledTemplates;
use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::declared_payloads::DeclaredPayloads;
use super::fixity::Fixity;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::open_literals::OpenLiterals;
use super::rust_fallback::RustFallback;
use super::template_reading::TemplateReading;
use super::type_context::TypeContext;
use super::type_flow::TypeFlow;
use super::waiting_locals::WaitingLocals;
use crate::core::{BindingId, Literal, ParsedTemplate, RustTemplate, TypeExprKind};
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
            TypedExprKind::Recur(_) => Fixity::Unfixed,
            TypedExprKind::Borrow(_, inner)
            | TypedExprKind::Deref(inner)
            | TypedExprKind::Try { value: inner, .. } => self.kind(inner, waiting),
            TypedExprKind::Control(control) => match BoundLiteral::of(value) {
                Some(literal) => self.kind(literal, waiting),
                None => self.control(control, waiting),
            },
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
            TypedLeaf::Global(binding) if self.callees.result_only().get(*binding).is_some() => {
                Fixity::OpenCall
            }
            TypedLeaf::Global(binding) if self.declares_type_parameters(*binding) => {
                Fixity::Unfixed
            }
            TypedLeaf::Rust(template) if Self::has_type_parameters(template) => Fixity::Unfixed,
            _ => Fixity::Evident,
        }
    }

    fn declares_type_parameters(&self, binding: BindingId) -> bool {
        (self.callees.plan().definition(binding))
            .is_some_and(|definition| !definition.scheme.params.is_empty())
    }

    fn has_type_parameters(template: &RustTemplate) -> bool {
        matches!(template.type_expr.kind(), TypeExprKind::Where(..))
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
        if values.is_empty() && !declared.generics().is_empty() {
            return Fixity::Unfixed;
        }
        let positions = GenericPositions::of_fields(declared.generics(), declared.types());
        TypeFlow::new(Some(&positions), self.all(values, waiting)).result_fixity()
    }

    fn call(&self, call: &PassedCall, waiting: &WaitingLocals) -> Fixity {
        let values: Vec<&TypedExpr> = call.arguments.iter().map(|each| &each.value).collect();
        match CalleeDefinitions::new(self.callees.plan()).of(call.callee) {
            CalleeDefinition::Function => {
                let callee = self.kind(call.callee, waiting);
                if callee == Fixity::OpenCall {
                    return callee;
                }
                self.passed(call.callee, self.all(&values, waiting))
            }
            CalleeDefinition::Template { .. } => self.template_call(call, waiting),
            CalleeDefinition::Unknown => match call.callee.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(local)) if waiting.is_waiting(local) => {
                    Fixity::OpenCall
                }
                TypedExprKind::Leaf(TypedLeaf::Global(_)) => {
                    self.passed(call.callee, self.all(&values, waiting))
                }
                _ => Fixity::Evident,
            },
        }
    }

    fn template_call(&self, call: &PassedCall, waiting: &WaitingLocals) -> Fixity {
        let plan = self.callees.plan();
        let Some(template) = CalledTemplates::new(self.callees.program(), plan).of(call.callee)
        else {
            return Fixity::Evident;
        };
        if Self::writes_a_type(&template.template) {
            return Fixity::Evident;
        }
        let reading = TemplateReading::of(&template.template);
        match self.passed(
            call.callee,
            self.template_arguments(call.arguments, waiting),
        ) {
            Fixity::OpenCall if !reading.holds_components() => Fixity::Evident,
            fixity => fixity,
        }
    }

    fn passed(&self, callee: &TypedExpr, arguments: Vec<Fixity>) -> Fixity {
        self.callees.with_positions(callee, |positions| {
            TypeFlow::new(positions, arguments).result_fixity()
        })
    }

    fn writes_a_type(template: &str) -> bool {
        ParsedTemplate::parse(template)
            .is_ok_and(|parsed| parsed.named_type_parameters().next().is_some())
    }
}
