use super::fragment::{Code, Fragment};
use super::let_statement::LetStatement;
use super::lifted_statement_writer::LiftedStatementWriter;
use crate::core::BindingId;
use crate::types::{TypedBinder, TypedExpr};

pub enum LiftedDeclaration {
    Temporary(String),
    EmptySlot(String),
    Local(TypedBinder),
    KeptBinder(TypedBinder),
}

impl LiftedDeclaration {
    const EMPTY: &'static str = "None";

    pub fn local(&self) -> Option<BindingId> {
        match self {
            Self::Temporary(_) | Self::EmptySlot(_) => None,
            Self::Local(binder) | Self::KeptBinder(binder) => Some(binder.binding),
        }
    }

    pub fn statement(
        &self,
        value: Option<&TypedExpr>,
        writer: &mut impl LiftedStatementWriter,
    ) -> Vec<Fragment> {
        let binding = match self {
            Self::Temporary(name) => name.clone(),
            Self::EmptySlot(name) => return Self::empty_slot(name).fragments(),
            Self::Local(binder) => writer.local_binding(binder),
            Self::KeptBinder(binder) => writer.kept_binder(binder),
        };
        let statement = match value {
            Some(value) => LetStatement::new(binding, writer.lifted_value(value)),
            None => LetStatement::declared(binding),
        };
        statement.fragments()
    }

    fn empty_slot(name: &str) -> LetStatement {
        LetStatement::new(format!("mut {name}"), Code::atom(Self::EMPTY))
    }
}
