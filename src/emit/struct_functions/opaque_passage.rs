use rustc_hash::FxHashSet;

use crate::core::{ParsedTemplate, TupleTemplate};
use crate::emit::called_templates::CalledTemplates;
use crate::emit::plan::EmitPlan;
use crate::ownership::TailLoop;
use crate::types::{
    PassedCall, TypedBlock, TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedProgram,
};

pub(super) struct OpaquePassage<'a> {
    program: &'a TypedProgram,
    templates: CalledTemplates<'a>,
    closures: FxHashSet<*const TypedExpr>,
}

impl<'a> OpaquePassage<'a> {
    pub(super) fn from_result_of(
        (program, plan): (&'a TypedProgram, &'a EmitPlan<'a>),
        definition: &TypedDefinition,
    ) -> Self {
        let mut passage = Self {
            program,
            templates: CalledTemplates::new(program, plan),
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
            TypedControl::Match(matched) => matched.sole_sure_arm(self.program).is_some(),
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
        } else if let Some(call) = PassedCall::of(value) {
            for position in self.sides_in_place(value) {
                self.pass_to(&call.arguments[position].value);
            }
        }
    }

    fn sides_in_place(&self, call: &TypedExpr) -> Vec<usize> {
        (self.templates.called_by(call))
            .and_then(|template| ParsedTemplate::parse(&template.template).ok())
            .map(|template| TupleTemplate::arguments_written_in_place(&template))
            .unwrap_or_default()
    }
}
