use rustc_hash::FxHashMap;

use super::new_scope::NewScope;
use super::open_scope::{OpenScope, ScopeKind};
use super::scope_ending::{DroppedStorage, HeldTemporary, ScopeEnding};
use super::scope_form::ScopeForm;
use super::scope_notes::{LastingHome, ScopeNote, ScopeNotes};
use super::temporaries::lasting_temporary::{LastingTemporary, TemporaryStorage};
use crate::core::BindingId;
use crate::ownership::loans::arm_exit::ArmExit;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_id::PointId;
use crate::types::owners::{HomePlace, NameHome};
use crate::types::{TypedArm, TypedBinder, TypedExpr, TypedMatch};

pub enum LeftValue<'v> {
    Unused,
    Of(&'v TypedExpr),
    OfArm(&'v TypedArm, &'v TypedMatch),
    Assigned,
}

pub struct LeftScopes<'w> {
    pub endings: Vec<ScopeEnding<'w>>,
    pub arms: Vec<ArmExit<'w>>,
}

pub enum EndedScopes {
    InTurn,
    Every,
}

pub struct DropScopes<'w> {
    open: Vec<OpenScope<'w>>,
    notes: ScopeNotes,
    kept: FxHashMap<BindingId, NameHome>,
    held: usize,
    left: LeftScopes<'w>,
}

impl<'v> From<Option<&'v TypedExpr>> for LeftValue<'v> {
    fn from(value: Option<&'v TypedExpr>) -> Self {
        value.map_or(Self::Unused, Self::Of)
    }
}

impl Default for DropScopes<'_> {
    fn default() -> Self {
        Self {
            open: vec![OpenScope::default()],
            notes: ScopeNotes::default(),
            kept: FxHashMap::default(),
            held: 0,
            left: LeftScopes {
                endings: Vec::new(),
                arms: Vec::new(),
            },
        }
    }
}

impl From<FxHashMap<BindingId, NameHome>> for DropScopes<'_> {
    fn from(kept: FxHashMap<BindingId, NameHome>) -> Self {
        Self {
            kept,
            ..Self::default()
        }
    }
}

impl<'w> From<DropScopes<'w>> for LeftScopes<'w> {
    fn from(scopes: DropScopes<'w>) -> Self {
        scopes.left
    }
}

impl<'w> DropScopes<'w> {
    pub fn note(&mut self, note: ScopeNote<'_>) {
        self.notes.add(note, OpenScope::innermost(&self.open));
    }

    pub fn notes(&self) -> &ScopeNotes {
        &self.notes
    }

    pub fn enter(&mut self, form: ScopeForm<'_>) {
        let scope = NewScope::within(&self.open, &self.notes).of(form);
        self.open.push(scope);
    }

    pub fn declare(&mut self, local: &'w TypedBinder) {
        let block = OpenScope::innermost(&self.open).homes.locals;
        let home = if let Some(home) = self.kept.get(&local.binding) {
            self.scope_of(*home)
        } else if self.open[block].lent.contains(&local.binding) {
            self.open[block].homes.owners.unwrap_or(block)
        } else {
            block
        };
        self.open[home].dropped.locals.push(local);
    }

    fn scope_of(&self, home: NameHome) -> usize {
        const ARM_AND_ITS_MATCH: usize = 1;
        let blocks = (self.open.iter().enumerate().rev()).filter(|(_, scope)| scope.is_a_block);
        let block = (blocks.map(|(position, _)| position))
            .nth(ARM_AND_ITS_MATCH + home.scopes_out)
            .expect("the declaring block is open");
        match home.place {
            HomePlace::Statement => block + 1,
            HomePlace::Block => self.open[block].homes.locals,
        }
    }

    pub fn hold(&mut self, value: &'w TypedExpr) -> LoanId {
        let loan = LoanId::Temporary(self.held);
        self.held += 1;
        let home = (self.notes.home_of(value)).unwrap_or(LastingHome {
            scope: OpenScope::innermost(&self.open).homes.temporaries,
            storage: TemporaryStorage::Unnamed,
        });
        let temporary = LastingTemporary {
            value,
            storage: home.storage,
        };
        let held = HeldTemporary { temporary, loan };
        self.open[home.scope].dropped.temporaries.push(held);
        loan
    }

    pub fn leave(&mut self, (end, held): (PointId, &Holdings), value: LeftValue<'w>) {
        let Some(scope) = self.open.pop() else {
            return;
        };
        if scope.dropped.is_empty() && !matches!(value, LeftValue::OfArm(..)) {
            return;
        }
        let carried = if self.uses(&value) {
            held.clone()
        } else {
            Holdings::default()
        };
        if let LeftValue::OfArm(arm, matched) = value
            && carried != Holdings::default()
        {
            (self.left.arms).push(ArmExit::new(arm, matched, carried.clone()));
        }
        self.end(end, scope.dropped, carried);
    }

    fn uses(&self, value: &LeftValue<'_>) -> bool {
        match value {
            LeftValue::Unused => false,
            LeftValue::Of(value) => !self.notes.discards(value),
            LeftValue::OfArm(arm, _) => {
                !(arm.body.tail()).is_some_and(|tail| self.notes.discards(tail))
            }
            LeftValue::Assigned => true,
        }
    }

    pub fn end_open(&mut self, ended: EndedScopes, (end, held): (PointId, &Holdings)) {
        let outermost = match ended {
            EndedScopes::InTurn => self.first_in_turn(),
            EndedScopes::Every => 0,
        };
        let dropped = (self.open[outermost..].iter())
            .map(|scope| scope.dropped.clone())
            .fold(DroppedStorage::default(), DroppedStorage::merged);
        self.end(end, dropped, held.clone());
    }

    fn first_in_turn(&self) -> usize {
        (self.open.iter())
            .rposition(|scope| scope.kind == ScopeKind::Turns)
            .map_or(self.open.len(), |turns| turns + 1)
    }

    fn end(&mut self, point: PointId, dropped: DroppedStorage<'w>, carried: Holdings) {
        if !dropped.is_empty() {
            self.left.endings.push(ScopeEnding {
                point,
                dropped,
                carried,
            });
        }
    }
}
