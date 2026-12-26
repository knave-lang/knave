mod argument_places;
mod kept_value_reports;

pub use kept_value_reports::KeptValueReports;

use rustc_hash::FxHashSet;

use crate::diagnostic::Diagnostic;
use crate::types::{TypedExpr, TypedProgram};
use argument_places::ArgumentPlaces;
use kept_value_reports::KeptValueReport;

pub(super) struct KeptByArgument<'p> {
    pub(super) argument: &'p TypedExpr,
    pub(super) returned: bool,
    pub(super) value: Option<(&'p TypedExpr, Diagnostic)>,
}

#[derive(Default)]
pub(super) struct KeptValues<'p> {
    known: FxHashSet<*const TypedExpr>,
    values: Vec<KeptValue<'p>>,
    returned: Vec<&'p TypedExpr>,
}

struct KeptValue<'p> {
    argument: &'p TypedExpr,
    diagnostic: Diagnostic,
}

impl<'p> KeptValues<'p> {
    pub(super) fn extend(&mut self, found: Vec<KeptByArgument<'p>>) {
        for KeptByArgument {
            argument,
            returned,
            value,
        } in found
        {
            if returned {
                self.returned.push(argument);
            }
            if let Some((kept, diagnostic)) = value
                && self.known.insert(std::ptr::from_ref(kept))
            {
                self.values.push(KeptValue {
                    argument,
                    diagnostic,
                });
            }
        }
    }

    pub(super) fn reports_of(self, program: &TypedProgram) -> KeptValueReports {
        if self.values.is_empty() && self.returned.is_empty() {
            return KeptValueReports::default();
        }
        let places = ArgumentPlaces::in_program(program);
        let reports = (self.values.into_iter())
            .filter_map(|value| {
                Some(KeptValueReport {
                    argument: places.of(value.argument)?,
                    diagnostic: value.diagnostic,
                })
            })
            .collect();
        let returned = (self.returned.into_iter())
            .filter_map(|argument| places.of(argument))
            .collect();
        KeptValueReports::new(reports, returned)
    }
}
