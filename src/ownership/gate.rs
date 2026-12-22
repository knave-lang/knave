use crate::diagnostic::Diagnostics;
use crate::types::{DroppedInlineSchemes, InlineSchemes, KeptInlineSchemes, TypedProgram};

use super::{OwnershipChecker, OwnershipVerdict};

pub trait OwnershipGate {
    type Schemes: InlineSchemes;

    fn verdict(program: &mut TypedProgram) -> Result<OwnershipVerdict, Diagnostics>;
}

pub struct EnforcedOwnership;

pub struct WaivedOwnership;

pub struct TextReportOwnership;

impl OwnershipGate for EnforcedOwnership {
    type Schemes = DroppedInlineSchemes;

    fn verdict(program: &mut TypedProgram) -> Result<OwnershipVerdict, Diagnostics> {
        OwnershipChecker::check(program)
    }
}

impl OwnershipGate for WaivedOwnership {
    type Schemes = DroppedInlineSchemes;

    fn verdict(program: &mut TypedProgram) -> Result<OwnershipVerdict, Diagnostics> {
        Ok(OwnershipChecker::waived(program).into())
    }
}

impl OwnershipGate for TextReportOwnership {
    type Schemes = KeptInlineSchemes;

    fn verdict(program: &mut TypedProgram) -> Result<OwnershipVerdict, Diagnostics> {
        WaivedOwnership::verdict(program)
    }
}
