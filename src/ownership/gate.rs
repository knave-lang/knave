use crate::types::{
    DroppedInlineSchemes, InlineSchemes, InstantiationReport, KeptInlineSchemes,
    ReturnedTemporaryBorrows, TypedProgram,
};

use super::{OwnershipChecker, OwnershipVerdict, RefusedOwnership};

pub trait OwnershipGate {
    type Schemes: InlineSchemes;

    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> Result<OwnershipVerdict, RefusedOwnership>;
}

pub struct EnforcedOwnership;

pub struct WaivedOwnership;

pub struct TextReportOwnership;

pub struct TemporaryReportOwnership;

impl OwnershipGate for EnforcedOwnership {
    type Schemes = DroppedInlineSchemes;

    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        OwnershipChecker::check(program, instantiations)
    }
}

impl OwnershipGate for WaivedOwnership {
    type Schemes = DroppedInlineSchemes;

    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        let verdict = TemporaryReportOwnership::verdict(program, instantiations)?;
        program.ownership.returned_temporaries = ReturnedTemporaryBorrows::default();
        Ok(verdict)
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
}

impl OwnershipGate for TemporaryReportOwnership {
    type Schemes = DroppedInlineSchemes;

    fn verdict(
        program: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        Ok(OwnershipChecker::findings(program, instantiations)
            .waived(program)
            .into())
    }
}
