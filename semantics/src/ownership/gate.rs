use crate::diagnostic::Diagnostics;
use crate::types::{
    DroppedInlineSchemes, InlineSchemes, InstantiationReport, KeptInlineSchemes, TypedProgram,
};

use super::loans::ClosureClashes;
use super::returned::ReturnedTemporaries;
use super::{OwnershipChecker, OwnershipVerdict, UntiedImplementors};

pub trait OwnershipGate {
    type Schemes: InlineSchemes;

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
    type Schemes = DroppedInlineSchemes;

    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> OwnershipVerdict {
        OwnershipChecker::check(program, instantiations)
    }

    fn check_after_the_final_run(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        UntiedImplementors::check(program).and_then(Self::without_certain_problems)
    }
}

impl EnforcedOwnership {
    fn without_certain_problems(mut program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        let mut problems = ReturnedTemporaries::in_program(&program);
        problems.extend(ClosureClashes::in_program(&program));
        if problems.is_empty() {
            return Ok(program);
        }
        problems.extend(std::mem::take(&mut program.warnings));
        Err(problems)
    }
}

impl OwnershipGate for WaivedOwnership {
    type Schemes = DroppedInlineSchemes;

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
    type Schemes = KeptInlineSchemes;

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
