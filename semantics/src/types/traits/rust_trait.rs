use std::rc::Rc;

use super::lowered_rows::LoweredRows;
use super::trait_rows_reach::TraitRowsReach;
use crate::core::{OrderTrait, RustTraitDeclaration};
use crate::types::fields::FieldRows;

pub struct RustTrait {
    pub path: Rc<str>,
    pub help: Option<Rc<str>>,
    pub associated: Option<Rc<str>>,
    pub reads_field: bool,
    rows: TraitRowsReach,
}

impl RustTrait {
    pub fn unreached(declaration: &RustTraitDeclaration) -> Self {
        Self {
            path: Rc::clone(&declaration.path),
            help: declaration.help.clone(),
            associated: None,
            reads_field: false,
            rows: TraitRowsReach::unreached(),
        }
    }

    pub fn lowered(declaration: &RustTraitDeclaration, rows: LoweredRows) -> Self {
        Self {
            rows: TraitRowsReach::lowered(rows),
            ..Self::unreached(declaration)
        }
    }

    pub fn written(path: Rc<str>, associated: Option<Rc<str>>, rows: LoweredRows) -> Self {
        Self {
            path,
            help: None,
            associated,
            reads_field: false,
            rows: TraitRowsReach::lowered(rows),
        }
    }

    pub(in crate::types) fn field_read(path: Rc<str>, read: Rc<str>, rows: FieldRows) -> Self {
        Self {
            path,
            help: None,
            associated: Some(read),
            reads_field: true,
            rows: TraitRowsReach::of_field(rows),
        }
    }

    pub fn is_order(&self) -> bool {
        self.path.as_ref() == OrderTrait::PATH
    }

    pub fn rows(&self) -> &TraitRowsReach {
        &self.rows
    }

    pub fn rows_mut(&mut self) -> &mut TraitRowsReach {
        &mut self.rows
    }
}
