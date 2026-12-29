use rustc_hash::FxHashSet;

use super::arm_exit::ArmExit;
use super::holdings::Holdings;
use super::lasting_temporary::{LastingTemporary, TemporaryStorage};
use super::loan_id::LoanId;
use super::loan_rules::LoanRules;
use super::point_id::PointId;
use super::scope_ending::{DroppedStorage, HeldTemporary, ScopeEnding};
use super::scope_notes::{BlockForm, LastingHome, ScopeNote, ScopeNotes};
use super::walked::Walked;
use crate::core::BindingId;
use crate::types::{TypedArm, TypedBinder, TypedBlock, TypedExpr, TypedMatch};

pub enum ScopeForm<'f> {
    Statement,
    Operand,
    Binding,
    Block {
        block: &'f TypedBlock,
        gives_a_borrow: bool,
    },
    Turns,
}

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
    kept: FxHashSet<BindingId>,
    left: LeftScopes<'w>,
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
    kept: usize,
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
            kept: FxHashSet::default(),
            left: LeftScopes {
                endings: Vec::new(),
                arms: Vec::new(),
            },
        }
    }
}

impl From<FxHashSet<BindingId>> for DropScopes<'_> {
    fn from(kept: FxHashSet<BindingId>) -> Self {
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

impl<'f> ScopeForm<'f> {
    pub fn of_block(block: &'f TypedBlock, rules: &LoanRules<'_>) -> Self {
        let gives_a_borrow =
            (block.tail()).is_some_and(|tail| rules.borrow_holding_types().include(&tail.ty));
        Self::Block {
            block,
            gives_a_borrow,
        }
    }
}

impl<'w> DropScopes<'w> {
    pub fn note(&mut self, note: ScopeNote<'_>) {
        let home = self.innermost().homes.owners;
        self.notes.add(note, home);
    }

    pub fn enter(&mut self, form: ScopeForm<'_>) {
        let scope = match form {
            ScopeForm::Binding if self.innermost().kind == ScopeKind::Joined => self.joined(),
            ScopeForm::Statement => self.leading_statement(),
            ScopeForm::Operand | ScopeForm::Binding => self.statement(),
            ScopeForm::Block {
                block,
                gives_a_borrow,
            } => {
                let mut scope = self.block_scope(block);
                if gives_a_borrow && self.innermost().kind != ScopeKind::Turns {
                    scope.homes.kept = self.innermost().homes.kept;
                }
                scope
            }
            ScopeForm::Turns => self.block(ScopeKind::Turns),
        };
        self.open.push(scope);
    }

    pub fn declare(&mut self, local: &'w TypedBinder) {
        let block = self.innermost().homes.locals;
        let home = if self.kept.contains(&local.binding) {
            self.innermost().homes.kept
        } else if self.open[block].lent.contains(&local.binding) {
            self.open[block].homes.owners
        } else {
            block
        };
        self.open[home].dropped.locals.push(local);
    }

    pub fn names(&self, value: &TypedExpr) -> bool {
        (self.notes.home_of(value)).is_some_and(|home| home.storage == TemporaryStorage::Owner)
    }

    pub fn hold(&mut self, value: &'w TypedExpr, loan: LoanId) {
        let home = (self.notes.home_of(value)).unwrap_or(LastingHome {
            scope: self.innermost().homes.temporaries,
            storage: TemporaryStorage::Unnamed,
        });
        let temporary = LastingTemporary {
            value,
            storage: home.storage,
        };
        let held = HeldTemporary { temporary, loan };
        self.open[home.scope].dropped.temporaries.push(held);
    }

    pub fn leave(&mut self, left: &Walked, value: LeftValue<'w>) {
        let Some(scope) = self.open.pop() else {
            return;
        };
        if scope.dropped.is_empty() && !matches!(value, LeftValue::OfArm(..)) {
            return;
        }
        let carried = if self.uses(&value) {
            left.held.clone()
        } else {
            Holdings::default()
        };
        if let LeftValue::OfArm(arm, matched) = value
            && carried != Holdings::default()
        {
            (self.left.arms).push(ArmExit::new(arm, matched, carried.clone()));
        }
        self.end(left.end, scope.dropped, carried);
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

    fn end(&mut self, point: PointId, dropped: DroppedStorage<'w>, carried: Holdings) {
        if !dropped.is_empty() {
            self.left.endings.push(ScopeEnding {
                point,
                dropped,
                carried,
            });
        }
    }

    fn innermost(&self) -> &OpenScope<'w> {
        self.open.last().expect("the root scope stays open")
    }

    fn leading_statement(&self) -> OpenScope<'w> {
        let mut statement = self.statement();
        statement.homes.kept = self.open.len();
        statement.homes.owners = self.innermost().homes.locals;
        statement
    }

    fn block_scope(&self, block: &TypedBlock) -> OpenScope<'w> {
        match self.notes.form_of(block) {
            Some(BlockForm::Joined) => self.joined(),
            Some(BlockForm::Lent(lent)) => self.lent_block(lent),
            None => self.block(ScopeKind::Plain),
        }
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
                kept: own,
            },
            kind,
            ..OpenScope::default()
        }
    }
}
