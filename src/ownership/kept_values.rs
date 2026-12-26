mod argument_places;
mod kept_value_reports;

pub use kept_value_reports::KeptValueReports;

use crate::diagnostic::Diagnostic;
use crate::types::{TypedExpr, TypedProgram};
use argument_places::{ArgumentPlaces, KeptArgument};
use kept_value_reports::KeptValueReport;

pub(super) struct KeptByArgument<'p> {
    pub(super) argument: &'p TypedExpr,
    pub(super) returned: bool,
    pub(super) value: Option<(&'p TypedExpr, Diagnostic)>,
}

#[derive(Default)]
pub(super) struct KeptValues<'p> {
    values: Vec<KeptValue<'p>>,
    returned: Vec<&'p TypedExpr>,
}

struct KeptValue<'p> {
    kept: &'p TypedExpr,
    arguments: Vec<&'p TypedExpr>,
    diagnostic: Diagnostic,
}

impl<'p> KeptValues<'p> {
    pub(super) fn extend(&mut self, found: Vec<KeptByArgument<'p>>) {
        for kept in found {
            if kept.returned {
                self.returned.push(kept.argument);
            }
            if let Some((value, diagnostic)) = kept.value {
                self.keep(kept.argument, value, diagnostic);
            }
        }
    }

    fn keep(&mut self, argument: &'p TypedExpr, kept: &'p TypedExpr, diagnostic: Diagnostic) {
        let known = (self.values.iter_mut()).find(|known| std::ptr::eq(known.kept, kept));
        match known {
            Some(known) => known.arguments.push(argument),
            None => self.values.push(KeptValue {
                kept,
                arguments: vec![argument],
                diagnostic,
            }),
        }
    }

    pub(super) fn reports_of(self, program: &TypedProgram) -> KeptValueReports {
        if self.values.is_empty() && self.returned.is_empty() {
            return KeptValueReports::default();
        }
        let places = ArgumentPlaces::in_program(program);
        let placed = |arguments: Vec<&TypedExpr>| -> Vec<KeptArgument> {
            (arguments.into_iter())
                .filter_map(|argument| places.of(argument))
                .collect()
        };
        let reports = (self.values.into_iter())
            .map(|value| KeptValueReport {
                arguments: placed(value.arguments),
                diagnostic: value.diagnostic,
            })
            .collect();
        KeptValueReports::new(reports, placed(self.returned))
    }
}
