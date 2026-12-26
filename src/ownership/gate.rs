use crate::types::{DroppedInlineSchemes, InlineSchemes, KeptInlineSchemes, TypedProgram};

use super::{OwnershipChecker, OwnershipVerdict, RefusedOwnership};

pub trait OwnershipGate {
    type Schemes: InlineSchemes;

    fn verdict(program: &mut TypedProgram) -> Result<OwnershipVerdict, RefusedOwnership>;
}

pub struct EnforcedOwnership;

pub struct WaivedOwnership;

pub struct TextReportOwnership;

impl OwnershipGate for EnforcedOwnership {
    type Schemes = DroppedInlineSchemes;

    fn verdict(program: &mut TypedProgram) -> Result<OwnershipVerdict, RefusedOwnership> {
        OwnershipChecker::check(program)
    }
}

impl OwnershipGate for WaivedOwnership {
    type Schemes = DroppedInlineSchemes;

    fn verdict(program: &mut TypedProgram) -> Result<OwnershipVerdict, RefusedOwnership> {
        Ok(OwnershipChecker::waived(program).into())
    }
}

impl OwnershipGate for TextReportOwnership {
    type Schemes = KeptInlineSchemes;

    fn verdict(program: &mut TypedProgram) -> Result<OwnershipVerdict, RefusedOwnership> {
        WaivedOwnership::verdict(program)
    }
}
