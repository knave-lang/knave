use super::every_borrow_kept::EveryBorrowKept;
use super::loan_slots::{FieldReads, WantedSlots};
use super::loans::{BodyWalk, LoanRules, PassedFlows};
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
        Self {
            program,
            rules: LoanRules::new(
                FieldReads::new(program),
                ResultTies::new(program),
                EveryBorrowKept,
            ),
        }
    }

    pub fn of<'e>(
        &self,
        call: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<Vec<ResultSource<'e>>> {
        let call = PassedCall::of(call)?;
        let ties = self.rules.ties().of(call)?;
        let flows = PassedFlows::of(call, &BodyWalk::new(&self.rules));
        let sources = (call.arguments)
            .iter()
            .enumerate()
            .filter_map(|(position, argument)| {
                let tie = ties.tie_at(position)?;
                let wanted = match &flows {
                    Some(flows) => wanted.reaching(&flows.links(position)),
                    None => wanted.reaching(&self.rules.ties().links(call.callee, position)),
                };
                let kept = KeptArgument {
                    argument,
                    parameter: call.parameter(position),
                    wanted,
                };
                (!kept.wanted.is_empty())
                    .then(|| ResultSource::kept_by_call(tie, kept, self.program))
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
                    let kept = KeptArgument {
                        argument,
                        parameter: call.parameter(position),
                        wanted: WantedSlots::all(),
                    };
                    let tie = ties?.tie_at(position)?;
                    Some(ResultSource::kept_by_call(tie, kept, self.program))
                })
                .collect()
        })
    }
}
