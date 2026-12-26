use rustc_hash::FxHashMap;

use super::spanned_forms::SpannedForms;
use super::symbol_role::SymbolRole;
use super::table_entry::TableEntry;
use crate::reader::Form;
use crate::source::Span;

#[derive(Default)]
pub struct EntryForms {
    numbers: FxHashMap<i128, Form>,
    roles: FxHashMap<SymbolRole, Form>,
}

impl EntryForms {
    const NO_PARENT: i128 = -1;

    pub fn form_of(&mut self, entry: TableEntry) -> Form {
        let span = entry.form.span();
        let parent = entry
            .parent
            .map_or(Self::NO_PARENT, |parent| parent.position() as i128);
        let mut parts = vec![
            entry.form,
            self.number(parent, span),
            self.number(entry.depth as i128, span),
            self.role(entry.role, span),
            self.number(entry.read_count as i128, span),
        ];
        parts.extend(
            entry
                .line_count
                .map(|line_count| self.number(line_count as i128, span)),
        );
        SpannedForms::list(parts, span)
    }

    fn number(&mut self, value: i128, span: Span) -> Form {
        self.numbers
            .entry(value)
            .or_insert_with(|| SpannedForms::number(value, span))
            .clone()
            .located_at(span)
    }

    fn role(&mut self, role: SymbolRole, span: Span) -> Form {
        self.roles
            .entry(role)
            .or_insert_with(|| SpannedForms::symbol(role.name(), span))
            .clone()
            .located_at(span)
    }
}
