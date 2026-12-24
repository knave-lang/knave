use std::mem;

use crate::diagnostic::Diagnostics;
use crate::types::{EndlessInstantiationCheck, TypedProgram};

pub struct FinalRun;

impl FinalRun {
    pub fn check(typed: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        Self::check_refusals(typed).and_then(EndlessInstantiationCheck::check)
    }

    fn check_refusals(mut typed: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        let mut refusals = mem::take(&mut typed.ownership.final_run_refusals);
        if refusals.has_errors() {
            refusals.extend(mem::take(&mut typed.warnings));
        }
        refusals.into_result(typed)
    }
}
