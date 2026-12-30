use crate::diagnostic::Diagnostics;
use crate::types::{InstantiationReport, TypedProgram};

use super::returned::ReturnedTemporaries;
use super::{OwnershipChecker, OwnershipVerdict, UntiedImplementors};

pub trait OwnershipGate {
    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> OwnershipVerdict;

    fn check_after_the_final_run(program: TypedProgram) -> Result<TypedProgram, Diagnostics>;
}

pub struct EnforcedOwnership;

pub struct WaivedOwnership;

pub struct TextReportOwnership;

impl OwnershipGate for EnforcedOwnership {
    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> OwnershipVerdict {
        OwnershipChecker::check(program, instantiations)
    }

    fn check_after_the_final_run(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        UntiedImplementors::check(program).and_then(ReturnedTemporaries::check)
    }
}

impl OwnershipGate for WaivedOwnership {
    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> OwnershipVerdict {
        OwnershipChecker::waived(program, instantiations).into()
    }

    fn check_after_the_final_run(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        Ok(program)
    }
}

impl OwnershipGate for TextReportOwnership {
    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> OwnershipVerdict {
        WaivedOwnership::verdict(program, instantiations)
    }

    fn check_after_the_final_run(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        WaivedOwnership::check_after_the_final_run(program)
    }
}
