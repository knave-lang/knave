use rustc_hash::FxHashSet;

use super::assemblies::Assemblies;
use crate::emit::written_values::HolderTemplate;
use crate::ownership::TailLoop;
use crate::types::{
    PassedCall, TypedBlock, TypedControl, TypedDefinition, TypedExpr, TypedExprKind,
};

pub(super) struct OpaquePassage<'a> {
    assemblies: Assemblies<'a>,
    closures: FxHashSet<*const TypedExpr>,
}

impl<'a> OpaquePassage<'a> {
    pub(super) fn from_result_of(assemblies: Assemblies<'a>, definition: &TypedDefinition) -> Self {
        let mut passage = Self {
            assemblies,
            closures: FxHashSet::default(),
        };
        if let Some(lambda) = definition.value.lambda_value() {
            let tail_loop = TailLoop::of(definition.binding, lambda);
            passage.enter(&lambda.body, tail_loop.as_ref());
        }
        passage
    }

    pub(super) fn reaches(&self, closure: &TypedExpr) -> bool {
        self.closures.contains(&std::ptr::from_ref(closure))
    }

    fn enter(&mut self, body: &TypedBlock, tail_loop: Option<&TailLoop>) {
        match (body.tail(), tail_loop) {
            (Some(tail), Some(_)) => self.pass_to_loop_exits(tail),
            (Some(tail), None) => self.pass_to(tail),
            (None, _) => {}
        }
    }

    fn pass_to_loop_exits(&mut self, tail: &TypedExpr) {
        match &tail.kind {
            TypedExprKind::Control(control) => {
                (control.tails().into_iter()).for_each(|exit| self.pass_to_loop_exits(exit));
            }
            _ => self.pass_to(tail),
        }
    }

    fn pass_to(&mut self, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Fn(_) => {
                self.closures.insert(std::ptr::from_ref(value));
            }
            TypedExprKind::Control(control) if self.is_straight(control) => {
                (control.tails().into_iter()).for_each(|tail| self.pass_to(tail));
            }
            _ => match Self::inlined_body(value) {
                Some((body, tail_loop)) => self.enter(body, tail_loop.as_ref()),
                None => self.pass_to_tuples(value),
            },
        }
    }

    fn is_straight(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::Block(_) => true,
            TypedControl::If(..) => false,
            TypedControl::Match(matched) => {
                matched.sole_sure_arm(self.assemblies.program()).is_some()
            }
        }
    }

    fn inlined_body(value: &TypedExpr) -> Option<(&TypedBlock, Option<TailLoop>)> {
        match &PassedCall::of(value)?.callee.kind {
            TypedExprKind::Fn(lambda) => Some((&lambda.body, TailLoop::of_closure(lambda))),
            _ => None,
        }
    }

    fn pass_to_tuples(&mut self, value: &TypedExpr) {
        if let TypedExprKind::Control(control) = &value.kind {
            (control.tails().into_iter()).for_each(|tail| self.pass_to_tuples(tail));
        } else if let Some((body, _)) = Self::inlined_body(value) {
            (body.tail().into_iter()).for_each(|tail| self.pass_to_tuples(tail));
        } else if self.is_tuple(value) {
            (value.children().into_iter()).for_each(|part| self.pass_to(part));
        }
    }

    fn is_tuple(&self, value: &TypedExpr) -> bool {
        (self.assemblies.called_template(value)).is_some_and(|template| {
            template.keeps_temporaries()
                && matches!(
                    HolderTemplate::of(&template.template),
                    Some(HolderTemplate::Tuple(_))
                )
        })
    }
}
