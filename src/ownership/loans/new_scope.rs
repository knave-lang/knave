use rustc_hash::FxHashSet;

use super::open_scope::{OpenScope, ScopeKind, StorageHomes};
use super::scope_form::ScopeForm;
use super::scope_notes::{BlockForm, ScopeNotes};
use crate::core::BindingId;
use crate::types::TypedBlock;

pub struct NewScope<'s, 'w> {
    own: usize,
    around: &'s OpenScope<'w>,
    notes: &'s ScopeNotes,
}

impl<'s, 'w> NewScope<'s, 'w> {
    pub fn within(open: &'s [OpenScope<'w>], notes: &'s ScopeNotes) -> Self {
        Self {
            own: open.len(),
            around: OpenScope::innermost(open),
            notes,
        }
    }

    pub fn of(self, form: ScopeForm<'_>) -> OpenScope<'w> {
        match form {
            ScopeForm::Binding if self.around.kind == ScopeKind::Joined => self.joined(),
            ScopeForm::Statement => self.leading_statement(),
            ScopeForm::Operand | ScopeForm::Binding => self.statement(),
            ScopeForm::Block {
                block,
                gives_a_borrow,
            } => {
                let mut scope = self.block_scope(block);
                if gives_a_borrow && self.around.kind != ScopeKind::Turns {
                    scope.homes.kept = self.around.homes.kept;
                }
                scope
            }
            ScopeForm::Turns => self.turns(),
            ScopeForm::Unlifted => self.unlifted(),
            ScopeForm::BlockOfArguments => self.block_of_arguments(),
        }
    }

    fn leading_statement(&self) -> OpenScope<'w> {
        let mut statement = self.statement();
        statement.homes.kept = self.own;
        statement.homes.owners = Some(self.around.homes.locals);
        statement
    }

    fn block_scope(&self, block: &TypedBlock) -> OpenScope<'w> {
        match self.notes.form_of(block) {
            Some(BlockForm::Joined { owners }) => self.joined_block(owners),
            Some(BlockForm::Lent { lent, owners }) => self.lent_block(lent, owners),
            None => self.block(ScopeKind::Plain),
        }
    }

    fn statement(&self) -> OpenScope<'w> {
        self.plain(StorageHomes {
            temporaries: self.own,
            ..self.around.homes
        })
    }

    fn unlifted(&self) -> OpenScope<'w> {
        self.plain(StorageHomes {
            owners: None,
            ..self.around.homes
        })
    }

    fn block_of_arguments(&self) -> OpenScope<'w> {
        OpenScope {
            homes: StorageHomes {
                temporaries: self.own,
                owners: self.around.homes.owners.or(Some(self.own)),
                ..self.around.homes
            },
            kind: ScopeKind::Arguments,
            ..OpenScope::default()
        }
    }

    fn plain(&self, homes: StorageHomes) -> OpenScope<'w> {
        OpenScope {
            homes,
            ..OpenScope::default()
        }
    }

    fn turns(&self) -> OpenScope<'w> {
        let mut turns = self.block(ScopeKind::Turns);
        turns.homes.owners = self.around.homes.owners;
        turns
    }

    fn joined(&self) -> OpenScope<'w> {
        OpenScope {
            homes: self.around.homes,
            kind: ScopeKind::Joined,
            ..OpenScope::default()
        }
    }

    fn joined_block(&self, owners: Option<usize>) -> OpenScope<'w> {
        let mut block = self.joined();
        block.homes.owners = owners;
        block
    }

    fn lent_block(&self, lent: FxHashSet<BindingId>, owners: Option<usize>) -> OpenScope<'w> {
        let mut block = self.block(ScopeKind::Plain);
        block.homes.owners = owners.or(Some(self.own));
        block.lent = lent;
        block
    }

    fn block(&self, kind: ScopeKind) -> OpenScope<'w> {
        OpenScope {
            homes: StorageHomes::all_in(self.own),
            kind,
            ..OpenScope::default()
        }
    }
}
