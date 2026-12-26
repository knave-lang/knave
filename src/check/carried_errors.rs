use crate::diagnostic::Diagnostics;
use crate::ownership::{KeptValueReports, OwnershipVerdict, PostponedErrors, RefusedOwnership};
use crate::types::TypedProgram;

#[derive(Default)]
pub(super) struct CarriedErrors {
    kept_values: KeptValueReports,
    postponed: PostponedErrors,
    part_moves: Diagnostics,
}

impl CarriedErrors {
    pub(super) fn followed_by(self, verdict: &mut OwnershipVerdict) -> Self {
        let kept_values = std::mem::take(&mut verdict.kept_values);
        let postponed = std::mem::take(&mut verdict.postponed);
        Self {
            kept_values: self.kept_values.followed_by(kept_values),
            postponed: self.postponed.confirmed_by(postponed),
            part_moves: std::mem::take(&mut verdict.part_moves).into_all(),
        }
    }

    pub(super) fn joined_to_refusal(self, refused: RefusedOwnership) -> Diagnostics {
        self.kept_values
            .followed_by(refused.kept_values)
            .joined_to(self.postponed.joined_to(refused.diagnostics))
    }

    pub(super) fn checked(self, typed: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        if self.is_empty() {
            return Ok(typed);
        }
        Err(self.joined_to(typed.warnings))
    }

    pub(super) fn joined_to(self, found: Diagnostics) -> Diagnostics {
        let mut errors = self.kept_values.joined_to(self.postponed.joined_to(found));
        errors.extend(self.part_moves);
        errors
    }

    fn is_empty(&self) -> bool {
        self.kept_values.is_empty() && self.postponed.is_empty() && self.part_moves.is_empty()
    }
}
