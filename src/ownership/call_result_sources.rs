use super::loan_slots::WantedSlots;
use super::result_source::ResultSource;
use super::result_ties::ResultTies;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub struct CallResultSources<'p> {
    program: &'p TypedProgram,
    ties: ResultTies<'p>,
}

impl<'p> CallResultSources<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: ResultTies::new(program),
        }
    }

    pub fn of<'e>(
        &self,
        call: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<Vec<ResultSource<'e>>> {
        let PassedCall { callee, arguments } = PassedCall::of(call)?;
        let ties = self.ties.of(callee)?;
        let sources = arguments
            .iter()
            .enumerate()
            .filter_map(|(position, argument)| {
                let tie = ties.tie_at(position)?;
                let passed = wanted.reaching(&self.ties.links(callee, position));
                let kept = (argument, passed);
                (!kept.1.is_empty()).then(|| ResultSource::kept_by_call(tie, kept, self.program))
            })
            .collect();
        Some(sources)
    }
}
