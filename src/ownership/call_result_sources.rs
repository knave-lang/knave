use std::rc::Rc;

use super::every_borrow_kept::EveryBorrowKept;
use super::loan_slots::{CoercedReferences, WantedSlots};
use super::loans::{BodyWalk, DividedValues, KeptReads, LoanRules, PassedFlows};
use super::result_source::{KeptArgument, ResultSource};
use super::result_ties::ResultTies;
use crate::core::EarlyDrops;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub struct CallResultSources<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
}

impl<'p> CallResultSources<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        let ties = Rc::new(ResultTies::new(program));
        Self {
            program,
            rules: LoanRules::new(
                DividedValues::new(Rc::clone(&ties)),
                ties,
                KeptReads::new(program, EveryBorrowKept),
            ),
        }
    }

    pub fn of<'e>(
        &self,
        call: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<Vec<ResultSource<'e>>> {
        let read_as = &call.ty;
        let call = PassedCall::of(call)?;
        let ties = self.rules.ties().of(call)?;
        let result = call.callee.ty.function_result().unwrap_or(read_as);
        let wanted = &CoercedReferences::between(result, read_as).behind(wanted);
        let flows = PassedFlows::of(call, &BodyWalk::new(&self.rules));
        let templates = &self.program.templates.borrows;
        let is_a_template = templates.read_template(call.callee, false, |_, _| true);
        let sources = (call.arguments)
            .iter()
            .enumerate()
            .filter_map(|(position, argument)| {
                let tie = ties.tie_at(position)?;
                let wanted = match &flows {
                    Some(flows) => wanted.reaching(&flows.links(position)),
                    None => wanted.reaching(&self.rules.values().call_links(call.callee, position)),
                };
                (!wanted.is_empty()).then(|| {
                    let kept = KeptArgument::new(argument, call.parameter(position), wanted);
                    let kept = if is_a_template {
                        kept.written_in_a_template()
                    } else {
                        kept
                    };
                    ResultSource::kept_by_call(tie, kept, self.program)
                })
            })
            .collect();
        Some(sources)
    }

    pub fn dropped_early<'e>(&self, call: &'e TypedExpr) -> Vec<ResultSource<'e>> {
        let Some(call) = PassedCall::of(call) else {
            return Vec::new();
        };
        let templates = &self.program.templates.borrows;
        templates.read_template(call.callee, Vec::new(), |template, ties| {
            let drops = EarlyDrops::of(template);
            (call.arguments.iter().enumerate())
                .filter(|(position, _)| drops.include_temporaries_of(*position))
                .filter_map(|(position, argument)| {
                    let parameter = call.parameter(position);
                    let kept = KeptArgument::new(argument, parameter, WantedSlots::all());
                    let tie = ties?.tie_at(position)?;
                    Some(ResultSource::kept_by_call(tie, kept, self.program))
                })
                .collect()
        })
    }
}
