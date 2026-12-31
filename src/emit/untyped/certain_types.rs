use rustc_hash::FxHashSet;

use super::literal_context::LiteralContext;
use super::number_traits::NumberTraits;
use super::passed_values::PassedValues;
use crate::core::{BindingId, Literal, RustTemplate, TypeExprKind};
use crate::emit::generic_callees::GenericCallees;
use crate::emit::generic_positions::{GenericPositions, GivenArguments};
use crate::emit::rust_fallback::RustFallback;
use crate::emit::type_anchor::{Certainty, TypeAnchor};
use crate::types::{
    ClosureAnnotations, Type, TypedArgument, TypedBinder, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedMatch, TypedStructExpr,
};

pub(in crate::emit) struct CertainTypes<'a> {
    callees: &'a GenericCallees<'a>,
    untyped_locals: FxHashSet<BindingId>,
}

impl<'a> CertainTypes<'a> {
    pub(in crate::emit) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self {
            callees,
            untyped_locals: FxHashSet::default(),
        }
    }

    pub(in crate::emit) fn bind_parameters(&mut self, closure: &TypedLambda) {
        let annotations = ClosureAnnotations::new(self.callees.program());
        let written = annotations.written_parameter_types(closure);
        let untyped = (closure.params.iter().zip(written)).filter(|(_, written)| written.is_none());
        self.untyped_locals
            .extend(untyped.map(|(parameter, _)| parameter.binding));
    }

    pub(in crate::emit) fn bind(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if !self.include(value) {
            self.untyped_locals.insert(binder.binding);
        }
    }

    pub(in crate::emit) fn bind_patterns(&mut self, matched: &TypedMatch) {
        if !self.include(&matched.value) {
            let names = matched.arms.iter().flat_map(|arm| arm.pattern.binders());
            self.untyped_locals.extend(names.map(|name| name.binding));
        }
    }

    pub(in crate::emit) fn beside(&self, value: &TypedExpr) -> LiteralContext {
        if self.include(value) {
            LiteralContext::Known
        } else {
            LiteralContext::Presumed
        }
    }

    pub(in crate::emit) fn beside_local(&self, local: BindingId) -> LiteralContext {
        if self.untyped_locals.contains(&local) {
            LiteralContext::Presumed
        } else {
            LiteralContext::Known
        }
    }

    fn include(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(leaf) => self.include_leaf(leaf, value),
            TypedExprKind::Call(callee, arguments) => self.include_result(callee, arguments),
            TypedExprKind::Borrow(_, inner)
            | TypedExprKind::Deref(inner)
            | TypedExprKind::Try { value: inner, .. }
            | TypedExprKind::Struct(TypedStructExpr::Field(inner, _)) => self.include(inner),
            TypedExprKind::Struct(_) | TypedExprKind::Variant(..) => {
                matches!(&value.ty, Type::Named(_, arguments) if arguments.is_empty())
            }
            TypedExprKind::Control(control) => self.include_result_of(control),
            TypedExprKind::Fn(_)
            | TypedExprKind::Recur(_)
            | TypedExprKind::Infer(_)
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Assign(_)
            | TypedExprKind::TraitObject(..) => false,
        }
    }

    fn include_result_of(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::If(_, then, otherwise) => self.include(then) || self.include(otherwise),
            TypedControl::Block(block) => match block.items.as_slice() {
                [TypedBodyItem::Expr(value)] => self.include(value),
                _ => false,
            },
            TypedControl::Match(_) => false,
        }
    }

    fn include_leaf(&self, leaf: &TypedLeaf, value: &TypedExpr) -> bool {
        match leaf {
            TypedLeaf::Local(local) => self.beside_local(*local) == LiteralContext::Known,
            TypedLeaf::Literal(Literal::Number(_)) => RustFallback::gives_the_type_of(value),
            TypedLeaf::Literal(_) | TypedLeaf::MacroCode(_) => true,
            TypedLeaf::Global(global, _) => self.has_a_concrete_type(*global),
            TypedLeaf::Rust(template) => !Self::is_generic(template),
        }
    }

    fn has_a_concrete_type(&self, global: BindingId) -> bool {
        (self.callees.plan().definition(global)).is_some_and(|definition| {
            definition.scheme.params.is_empty()
                && definition.template_with_a_type_left_out().is_none()
        })
    }

    fn is_generic(template: &RustTemplate) -> bool {
        matches!(template.type_expr.kind(), TypeExprKind::Where(..))
            || RustTemplate::has_a_type_left_out_of(&template.type_expr)
    }

    fn include_result(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> bool {
        match self.callees.positions_of_callee(callee) {
            Some(positions) => {
                let certain = self;
                positions.fix_the_result(&GivenValues {
                    values: arguments,
                    certain,
                })
            }
            None => self.include(callee) || self.include_receiver(callee, arguments),
        }
    }

    fn include_receiver(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(_)))
            && (arguments.first()).is_some_and(|receiver| self.include(&receiver.value))
    }

    pub(in crate::emit) fn contexts(
        &self,
        positions: &GenericPositions,
        values: &(impl PassedValues + ?Sized),
        outer: LiteralContext,
    ) -> Vec<LiteralContext> {
        let certain = self;
        positions.contexts(&GivenValues { values, certain }, outer)
    }
}

struct GivenValues<'s, V: ?Sized> {
    values: &'s V,
    certain: &'s CertainTypes<'s>,
}

impl<V: PassedValues + ?Sized> GivenArguments for GivenValues<'_, V> {
    fn count(&self) -> usize {
        self.values.count()
    }

    fn read_a_context(&self, position: usize) -> bool {
        LiteralContext::is_read_by(self.values.value(position))
    }

    fn certainty(&self, position: usize) -> Certainty {
        TypeAnchor::new(self.certain.callees).certainty(self.values.value(position))
    }

    fn beside(&self, position: usize) -> LiteralContext {
        self.certain.beside(self.values.value(position))
    }

    fn are_one_number(&self) -> bool {
        let types = (0..self.values.count()).map(|position| &self.values.value(position).ty);
        NumberTraits::are_one_number(types)
    }
}
