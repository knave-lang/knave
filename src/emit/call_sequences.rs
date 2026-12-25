use super::argument_roles::ArgumentRoles;
use super::called_templates::CalledTemplates;
use super::generic_callees::GenericCallees;
use super::part_sequence::PartSequence;
use crate::core::RustTemplate;
use crate::ownership::{CallForm, ConflictingArguments, DefinitionLocals};
use crate::types::{PassedCall, SyntheticTemplate, TypedExprKind};

pub(super) struct CallSequences<'a> {
    callees: &'a GenericCallees<'a>,
    locals: DefinitionLocals<'a>,
}

impl<'a> CallSequences<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>, locals: DefinitionLocals<'a>) -> Self {
        Self { callees, locals }
    }

    pub(super) fn of(&self, call: &PassedCall) -> PartSequence {
        let templates = CalledTemplates::new(self.callees.program(), self.callees.plan());
        let callee = call.arguments.len();
        match (self.locals).call_form(*call, |callee| templates.of(callee)) {
            CallForm::InlinedLiteral(_) => PartSequence::as_written(callee + 1),
            CallForm::Template(template) => self.of_template(&template, call),
            CallForm::BlockOfArguments { last } => Self::of_block(call, last),
            CallForm::TraitMethod(_) | CallForm::Plain => PartSequence::passed(
                Self::with_closures_last(call, vec![callee], (0..callee).collect()),
            ),
        }
    }

    fn of_block(call: &PassedCall, last: usize) -> PartSequence {
        let conflicts = ConflictingArguments::of(*call);
        let callee = call.arguments.len();
        let (bound, passed): (Vec<usize>, Vec<usize>) = (0..callee)
            .partition(|position| !conflicts.takes_mutably(*position) && *position <= last);
        let before = [&bound[..], &[callee]].concat();
        PartSequence::bound(Self::with_closures_last(call, before, passed), bound)
    }

    fn with_closures_last(call: &PassedCall, before: Vec<usize>, passed: Vec<usize>) -> Vec<usize> {
        let (closures, values): (Vec<usize>, Vec<usize>) =
            (passed.into_iter()).partition(|position| Self::is_closure(call, *position));
        [before, values, closures].concat()
    }

    fn of_template(&self, template: &RustTemplate, call: &PassedCall) -> PartSequence {
        if *template.template == *SyntheticTemplate::MAP_UPDATE.text() {
            return Self::of_map_update(call);
        }
        let callee = call.arguments.len();
        let judged = (self.callees.plan().templates()).template(&template.template);
        let places = ArgumentRoles::of(&judged, call.arguments).places();
        if judged.argument_order().binds_arguments(&places) {
            let bound = (0..callee).collect();
            return PartSequence::bound((0..=callee).collect(), bound);
        }
        let mut order = judged
            .argument_order()
            .of_typing(|position| Self::is_closure(call, position));
        order.push(callee);
        PartSequence::passed(order)
    }

    fn of_map_update(call: &PassedCall) -> PartSequence {
        let callee = call.arguments.len();
        let (inlined, bound): (Vec<usize>, Vec<usize>) =
            (0..callee).partition(|position| Self::is_closure(call, *position));
        let order = [&bound[..], &inlined, &[callee]].concat();
        PartSequence::bound(order, bound)
    }

    fn is_closure(call: &PassedCall, position: usize) -> bool {
        (call.arguments.get(position))
            .is_some_and(|argument| matches!(argument.value.kind, TypedExprKind::Fn(_)))
    }
}
