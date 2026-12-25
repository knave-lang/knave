use rustc_hash::FxHashMap;

use super::row_index::RowIndex;
use super::spanned_forms::SpannedForms;
use crate::core::{BinderOrigin, BindingId};
use crate::reader::Form;
use crate::source::Span;

#[derive(Default)]
pub struct FormTable {
    rows: Vec<TableRow>,
    open_rows: Vec<RowIndex>,
}

struct TableRow {
    form: Option<Form>,
    parent: Option<RowIndex>,
    depth: usize,
    role: SymbolRole,
    binding: Option<BindingId>,
}

#[derive(Clone, Copy, PartialEq)]
enum SymbolRole {
    Binds,
    Introduces,
    Reads,
    Neither,
}

impl FormTable {
    const NO_PARENT: i128 = -1;

    pub fn open(&mut self) -> RowIndex {
        let row = self.push(None, SymbolRole::Neither, None);
        self.open_rows.push(row);
        row
    }

    pub fn close(&mut self, row: RowIndex, form: &Form) {
        let closed = self.open_rows.pop();
        debug_assert_eq!(
            closed,
            Some(row),
            "rows close in the reverse order they open"
        );
        self.rows[row.position()].form = Some(form.clone());
    }

    pub fn leaf(&mut self, form: &Form) {
        self.push(Some(form.clone()), SymbolRole::Neither, None);
    }

    pub fn binder(&mut self, form: &Form, binding: BindingId, origin: BinderOrigin) {
        let role = SymbolRole::of_binder(origin);
        self.push(Some(form.clone()), role, Some(binding));
    }

    pub fn reference(&mut self, form: &Form, binding: BindingId) {
        self.push(Some(form.clone()), SymbolRole::Reads, Some(binding));
    }

    pub fn references(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.rows
            .iter()
            .filter(|row| row.role == SymbolRole::Reads)
            .filter_map(|row| row.binding)
    }

    pub fn into_entries(self) -> Vec<Form> {
        let reads = self.read_counts();
        self.rows
            .iter()
            .map(|row| Self::entry(row, &reads))
            .collect()
    }

    fn push(
        &mut self,
        form: Option<Form>,
        role: SymbolRole,
        binding: Option<BindingId>,
    ) -> RowIndex {
        let parent = self.open_rows.last().copied();
        let depth = parent.map_or(0, |parent| self.rows[parent.position()].depth + 1);
        let row = RowIndex::new(self.rows.len());
        self.rows.push(TableRow {
            form,
            parent,
            depth,
            role,
            binding,
        });
        row
    }

    fn read_counts(&self) -> FxHashMap<BindingId, usize> {
        let mut reads = FxHashMap::default();
        for binding in self.references() {
            *reads.entry(binding).or_insert(0) += 1;
        }
        reads
    }

    fn entry(row: &TableRow, reads: &FxHashMap<BindingId, usize>) -> Form {
        let form = row.form.clone().expect("every opened row is closed");
        let span = form.span();
        let read_count = match (row.role, row.binding) {
            (SymbolRole::Binds | SymbolRole::Introduces, Some(binding)) => {
                reads.get(&binding).copied().unwrap_or(0)
            }
            _ => 0,
        };
        let parent = row
            .parent
            .map_or(Self::NO_PARENT, |parent| parent.position() as i128);
        let parts = vec![
            form,
            SpannedForms::number(parent, span),
            SpannedForms::number(row.depth as i128, span),
            row.role.symbol(span),
            SpannedForms::number(read_count as i128, span),
        ];
        SpannedForms::list(parts, span)
    }
}

impl SymbolRole {
    fn of_binder(origin: BinderOrigin) -> Self {
        match origin {
            BinderOrigin::Written => Self::Binds,
            BinderOrigin::Introduced => Self::Introduces,
            BinderOrigin::NamedByCompiler => Self::Neither,
        }
    }

    fn symbol(self, span: Span) -> Form {
        let spelled = match self {
            Self::Binds => "binds",
            Self::Introduces => "introduces",
            Self::Reads => "reads",
            Self::Neither => "none",
        };
        SpannedForms::symbol(spelled, span)
    }
}

#[cfg(test)]
mod tests {
    use super::FormTable;
    use crate::core::{BinderOrigin, BindingId};
    use crate::lint::expanded_source::ExpandedSource;
    use crate::reader::{Form, FormKind, Symbol};
    use crate::source::{SourceId, Span};

    struct TableFixture;

    impl TableFixture {
        const ROLE_FROM_END: usize = 1;
        const READS_FROM_END: usize = 0;
        const PARENT_FROM_END: usize = 3;

        fn rows(source: &str) -> Vec<String> {
            ExpandedSource::expand(source).table_rows("area")
        }

        fn parent_of(row: &str) -> usize {
            row.rsplit(' ')
                .nth(Self::PARENT_FROM_END)
                .and_then(|parent| parent.parse().ok())
                .expect("a row names its parent's index")
        }

        fn row_of<'r>(rows: &'r [String], form: &str) -> Vec<&'r str> {
            Self::column_of(rows, form, Self::ROLE_FROM_END)
        }

        fn reads_of<'r>(rows: &'r [String], form: &str) -> Vec<&'r str> {
            Self::column_of(rows, form, Self::READS_FROM_END)
        }

        fn column_of<'r>(rows: &'r [String], form: &str, from_end: usize) -> Vec<&'r str> {
            rows.iter()
                .filter(|row| row.starts_with(&format!("{form} ")))
                .map(|row| {
                    row.rsplit(' ')
                        .nth(from_end)
                        .expect("a row has every column")
                })
                .collect()
        }
    }

    #[test]
    #[should_panic(expected = "rows close in the reverse order they open")]
    fn closing_an_outer_row_first_is_refused() {
        let span = Span::new(SourceId::new(0), 0..0);
        let form = Form::new(FormKind::Symbol(Symbol::new("row")), span);
        let mut table = FormTable::default();
        let outer = table.open();
        table.open();
        table.close(outer, &form);
    }

    #[test]
    fn a_local_binder_binds_and_its_use_reads() {
        let rows = TableFixture::rows("(defn area (width) (let (unused 1) width))");
        assert_eq!(TableFixture::row_of(&rows, "unused"), ["binds"]);
        assert_eq!(TableFixture::row_of(&rows, "width"), ["binds", "reads"]);
    }

    #[test]
    fn a_binder_that_a_macro_introduced_introduces_and_counts_its_reads() {
        let rows = TableFixture::rows(
            "(defrule with-scratch ((body) (let (scratch 0) (do scratch body))))\n\
             (defn area (width) (with-scratch width))",
        );
        assert_eq!(
            TableFixture::row_of(&rows, "scratch"),
            ["introduces", "reads"]
        );
        assert_eq!(TableFixture::reads_of(&rows, "scratch"), ["1", "0"]);
    }

    #[test]
    fn a_binder_that_a_macro_built_introduces() {
        let rows = TableFixture::rows(
            "(use code first list symbol)\n\
             (defmacro with-it (value body)\n\
               (list (quote let) (list (symbol (first body) \"it\") value) body))\n\
             (defn area (width) (with-it 1 (+ width 1)))",
        );
        assert_eq!(TableFixture::row_of(&rows, "it"), ["introduces"]);
    }

    #[test]
    fn a_binder_that_the_compiler_names_is_neither() {
        let span = Span::new(SourceId::new(0), 0..0);
        let form = Form::new(FormKind::Symbol(Symbol::new("argument-1")), span);
        let mut table = FormTable::default();
        table.binder(
            &form,
            BindingId::from_index(0),
            BinderOrigin::NamedByCompiler,
        );
        let entries = table.into_entries();
        assert_eq!(entries[0].to_string(), "(argument-1 -1 0 none 0)");
    }

    #[test]
    fn a_binder_counts_the_reads_of_its_binding() {
        let rows = TableFixture::rows(
            "(defn area (width) (let (twice 1 unused 2) (+ twice twice width)))",
        );
        assert_eq!(TableFixture::reads_of(&rows, "twice"), ["2", "0", "0"]);
        assert_eq!(TableFixture::reads_of(&rows, "unused"), ["0"]);
    }

    #[test]
    fn a_kernel_head_is_neither() {
        let rows = TableFixture::rows("(defn area (width) width)");
        assert_eq!(TableFixture::row_of(&rows, "fn"), ["none"]);
    }

    #[test]
    fn a_call_s_callee_row_follows_the_call_row() {
        let rows = TableFixture::rows("(defn area (width) ((fn (x) x) width))");
        let callee = rows
            .iter()
            .position(|row| row.starts_with("(fn (x) x) "))
            .expect("the callee has a row");
        assert!(
            rows[callee - 1].starts_with("((fn (x) x) width) "),
            "{rows:?}"
        );
        assert_eq!(TableFixture::parent_of(&rows[callee]), callee - 1);
    }

    #[test]
    fn a_child_points_at_its_parent_one_level_deeper() {
        let rows = TableFixture::rows("(defn area (width) width)");
        assert_eq!(rows[0].split(' ').rev().nth(3), Some("-1"));
        assert!(rows.iter().skip(1).all(|row| !row.contains(" -1 ")));
    }

    #[test]
    fn a_pattern_variable_binds_and_a_short_variant_reads_its_variant() {
        let rows = TableFixture::rows(
            "(defenum shape (circle i64) dot)\n(defn area (form) (match form ((circle radius) radius) (dot 0)))",
        );
        assert_eq!(TableFixture::row_of(&rows, "radius"), ["binds", "reads"]);
        assert_eq!(TableFixture::row_of(&rows, "circle"), ["reads"]);
    }

    #[test]
    fn a_quoted_datum_adds_no_rows() {
        let rows = TableFixture::rows(
            "(use code value-eq)\n(defn area (name) (value-eq name (quote total)))",
        );
        assert!(TableFixture::row_of(&rows, "total").is_empty());
    }
}
