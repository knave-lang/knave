use super::binder_origins::BinderOrigins;
use super::binding_symbols::BindingSymbols;
use super::form_table::FormTable;
use super::row_index::RowIndex;
use super::spanned_forms::SpannedForms;
use crate::core::BindingId;
use crate::reader::{Form, FormKind, Symbol};
use crate::source::Span;

pub struct ReadBackWriter<'w, 's> {
    origins: BinderOrigins<'w>,
    symbols: &'w mut BindingSymbols<'s>,
    table: &'w mut FormTable,
}

impl<'w, 's> ReadBackWriter<'w, 's> {
    pub fn new(
        origins: BinderOrigins<'w>,
        symbols: &'w mut BindingSymbols<'s>,
        table: &'w mut FormTable,
    ) -> Self {
        Self {
            origins,
            symbols,
            table,
        }
    }

    pub fn open(&mut self) -> RowIndex {
        self.table.open()
    }

    pub fn close(&mut self, row: RowIndex, parts: Vec<Form>, span: Span) -> Form {
        let form = SpannedForms::list(parts, span);
        self.table.close(row, &form);
        form
    }

    pub fn leaf(&mut self, form: Form) -> Form {
        self.table.leaf(&form);
        form
    }

    pub fn binder(&mut self, binding: BindingId, span: Span) -> Form {
        let form = self.symbol(binding, None, span);
        self.table
            .binder(&form, binding, self.origins.origin(binding, span));
        form
    }

    pub fn reference(&mut self, binding: BindingId, written: Option<&str>, span: Span) -> Form {
        let form = self.symbol(binding, written, span);
        self.table.reference(&form, binding);
        form
    }

    fn symbol(&mut self, binding: BindingId, written: Option<&str>, span: Span) -> Form {
        let symbol = self.symbols.symbol(binding);
        let symbol = match written {
            Some(name) => Symbol::with_scopes(name, symbol.scopes().clone()),
            None => symbol,
        };
        Form::new(FormKind::Symbol(symbol), span)
    }
}
