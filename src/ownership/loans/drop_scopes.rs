use rustc_hash::FxHashSet;

use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::point_id::PointId;
use super::scope_ending::{DroppedStorage, HeldTemporary, ScopeEnding};
use super::scope_notes::{BlockForm, ScopeNote, ScopeNotes};
use super::walked::Walked;
use crate::core::BindingId;
use crate::types::{TypedBinder, TypedBlock, TypedExpr};

pub enum ScopeForm<'f> {
    Statement,
    Binding,
    Block(&'f TypedBlock),
    Turns,
}

pub enum LeftValue<'v> {
    Unused,
    Of(&'v TypedExpr),
    Assigned,
}

pub enum EndedScopes {
    InTurn,
    Every,
}

pub struct DropScopes<'w> {
    open: Vec<OpenScope<'w>>,
    notes: ScopeNotes,
    endings: Vec<ScopeEnding<'w>>,
}

#[derive(Default)]
struct OpenScope<'w> {
    homes: StorageHomes,
    lent: FxHashSet<BindingId>,
    dropped: DroppedStorage<'w>,
    kind: ScopeKind,
}

#[derive(Clone, Copy, Default)]
struct StorageHomes {
    locals: usize,
    temporaries: usize,
    owners: usize,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum ScopeKind {
    #[default]
    Plain,
    Joined,
    Turns,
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
            endings: Vec::new(),
        }
    }
}

impl<'w> DropScopes<'w> {
    pub fn note(&mut self, note: ScopeNote<'_>) {
        let homes = self.innermost().homes;
        let home = match note {
            ScopeNote::Extended(_) => homes.locals,
            _ => homes.owners,
        };
        self.notes.add(note, home);
    }

    pub fn enter(&mut self, form: ScopeForm<'_>) {
        let scope = match form {
            ScopeForm::Binding if self.innermost().kind == ScopeKind::Joined => self.joined(),
            ScopeForm::Statement | ScopeForm::Binding => self.statement(),
            ScopeForm::Block(block) => match self.notes.form_of(block) {
                Some(BlockForm::Joined) => self.joined(),
                Some(BlockForm::Lent(lent)) => self.lent_block(lent),
                None => self.block(ScopeKind::Plain),
            },
            ScopeForm::Turns => self.block(ScopeKind::Turns),
        };
        self.open.push(scope);
    }

    pub fn declare(&mut self, local: &'w TypedBinder) {
        let block = self.innermost().homes.locals;
        let home = if self.open[block].lent.contains(&local.binding) {
            self.open[block].homes.owners
        } else {
            block
        };
        self.open[home].dropped.locals.push(local);
    }

    pub fn hold(&mut self, value: &'w TypedExpr, loan: LoanId) {
        let home = (self.notes.owner_of(value)).unwrap_or(self.innermost().homes.temporaries);
        let held = HeldTemporary { value, loan };
        self.open[home].dropped.temporaries.push(held);
    }

    pub fn leave(&mut self, left: &Walked, value: LeftValue<'_>) {
        let Some(scope) = self.open.pop() else {
            return;
        };
        if scope.dropped.is_empty() {
            return;
        }
        let is_used = match value {
            LeftValue::Unused => false,
            LeftValue::Of(value) => !self.notes.discards(value),
            LeftValue::Assigned => true,
        };
        let carried = if is_used {
            left.held.clone()
        } else {
            Holdings::default()
        };
        self.end(left.end, scope.dropped, carried);
    }

    pub fn end_open(&mut self, ended: EndedScopes, left: &Walked) {
        let outermost = match ended {
            EndedScopes::InTurn => self.first_in_turn(),
            EndedScopes::Every => 0,
        };
        let dropped = (self.open[outermost..].iter())
            .map(|scope| scope.dropped.clone())
            .fold(DroppedStorage::default(), DroppedStorage::merged);
        self.end(left.end, dropped, left.held.clone());
    }

    fn first_in_turn(&self) -> usize {
        (self.open.iter())
            .rposition(|scope| scope.kind == ScopeKind::Turns)
            .map_or(self.open.len(), |turns| turns + 1)
    }

    pub fn into_endings(self) -> Vec<ScopeEnding<'w>> {
        self.endings
    }

    fn end(&mut self, point: PointId, dropped: DroppedStorage<'w>, carried: Holdings) {
        if !dropped.is_empty() {
            self.endings.push(ScopeEnding {
                point,
                dropped,
                carried,
            });
        }
    }

    fn innermost(&self) -> &OpenScope<'w> {
        self.open.last().expect("the root scope stays open")
    }

    fn statement(&self) -> OpenScope<'w> {
        OpenScope {
            homes: StorageHomes {
                temporaries: self.open.len(),
                ..self.innermost().homes
            },
            ..OpenScope::default()
        }
    }

    fn joined(&self) -> OpenScope<'w> {
        OpenScope {
            homes: self.innermost().homes,
            kind: ScopeKind::Joined,
            ..OpenScope::default()
        }
    }

    fn lent_block(&self, lent: FxHashSet<BindingId>) -> OpenScope<'w> {
        let mut block = self.block(ScopeKind::Plain);
        block.homes.owners = self.innermost().homes.owners;
        block.lent = lent;
        block
    }

    fn block(&self, kind: ScopeKind) -> OpenScope<'w> {
        let own = self.open.len();
        OpenScope {
            homes: StorageHomes {
                locals: own,
                temporaries: own,
                owners: own,
            },
            kind,
            ..OpenScope::default()
        }
    }
}
