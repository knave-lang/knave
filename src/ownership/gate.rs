use crate::types::{
    DroppedInlineSchemes, InlineSchemes, InstantiationReport, KeptInlineSchemes, TypedProgram,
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
        Ok(OwnershipChecker::waived(program, instantiations).into())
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
