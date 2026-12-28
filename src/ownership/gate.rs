use crate::diagnostic::Diagnostics;
use crate::types::{
    DroppedInlineSchemes, InlineSchemes, InstantiationReport, KeptInlineSchemes, TypedProgram,
};

use super::returned::ReturnedTemporaries;
use super::{OwnershipChecker, OwnershipVerdict, RefusedOwnership, UntiedImplementors};

pub trait OwnershipGate {
    type Schemes: InlineSchemes;

    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> Result<OwnershipVerdict, RefusedOwnership>;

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
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        OwnershipChecker::check(program, instantiations)
    }

    fn check_after_the_final_run(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        UntiedImplementors::check(program).and_then(ReturnedTemporaries::check)
    }
}

impl OwnershipGate for WaivedOwnership {
    type Schemes = DroppedInlineSchemes;

    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        Ok(OwnershipChecker::waived(program, instantiations).into())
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
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        WaivedOwnership::verdict(program, instantiations)
    }

    fn check_after_the_final_run(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        WaivedOwnership::check_after_the_final_run(program)
    }
}
