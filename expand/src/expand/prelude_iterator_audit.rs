use std::collections::BTreeSet;
use std::path::PathBuf;

use super::{Expander, Program};
use crate::core::{
    BindingId, Expr, ExprKind, ItemKind, Leaf, ModulePath, Native, RustTemplate, TypeExpr,
    TypeExprKind,
};
use crate::modules::ModuleSources;
use crate::source::SourceMap;

struct PreludeIteratorAudit {
    program: Program,
}

impl PreludeIteratorAudit {
    const ITERATOR: &str = "iterator";

    const PROBES: [(&str, fn()); 14] = [
        ("range", Self::changes_a_number_after_a_range),
        ("map", Self::changes_text_that_a_map_holds),
        ("filter", Self::changes_text_that_a_filter_holds),
        ("enumerate", Self::changes_text_that_an_enumeration_holds),
        ("zip", Self::changes_text_that_a_zip_holds),
        ("take", Self::changes_text_that_a_take_holds),
        ("take-while", Self::changes_text_that_a_take_while_holds),
        ("copied", Self::changes_items_that_a_copy_reads),
        ("windows", Self::changes_items_that_windows_read),
        ("chunks", Self::changes_items_that_chunks_read),
        ("reverse", Self::changes_items_that_a_reverse_reads),
        ("chars", Self::changes_text_that_chars_read),
        ("lines", Self::changes_text_that_lines_read),
        ("split", Self::changes_text_that_a_split_reads),
    ];

    const NATIVES_THAT_BORROW_NOTHING: [&str; 1] = ["line-seq"];

    fn changes_a_number_after_a_range() {
        let mut end = 2;
        let _holder = 0..end;
        end += 1;
        assert_eq!(end, 3);
    }

    fn changes_text_that_a_map_holds() {
        let mut text = String::from("a");
        let _holder = vec![&text].into_iter().map(|item| item.len());
        text.push('b');
    }

    fn changes_text_that_a_filter_holds() {
        let mut text = String::from("a");
        let _holder = vec![&text].into_iter().filter(|item| item.is_empty());
        text.push('b');
    }

    fn changes_text_that_an_enumeration_holds() {
        let mut text = String::from("a");
        let _holder = (0_i64..).zip(vec![&text]);
        text.push('b');
    }

    fn changes_text_that_a_zip_holds() {
        let mut text = String::from("a");
        let _holder = vec![&text].into_iter().zip(vec![&text]);
        text.push('b');
    }

    fn changes_text_that_a_take_holds() {
        let mut text = String::from("a");
        let _holder = vec![&text].into_iter().take(1);
        text.push('b');
    }

    fn changes_text_that_a_take_while_holds() {
        let mut text = String::from("a");
        let _holder = vec![&text].into_iter().take_while(|item| item.is_empty());
        text.push('b');
    }

    fn changes_items_that_a_copy_reads() {
        let mut items = vec![1];
        let _holder = items.iter().copied();
        items.push(2);
    }

    fn changes_items_that_windows_read() {
        let mut items = vec![1];
        let _holder = items.windows(1);
        items.push(2);
    }

    fn changes_items_that_chunks_read() {
        let mut items = vec![1];
        let _holder = items.chunks(1);
        items.push(2);
    }

    fn changes_items_that_a_reverse_reads() {
        let mut items = vec![1];
        let _holder = items.iter().rev();
        items.push(2);
    }

    fn changes_text_that_chars_read() {
        let mut text = String::from("a");
        let _holder = text.chars();
        text.push('b');
    }

    fn changes_text_that_lines_read() {
        let mut text = String::from("a");
        let _holder = text.lines();
        text.push('b');
    }

    fn changes_text_that_a_split_reads() {
        let mut text = String::from("a");
        let mut separator = String::from(",");
        let _holder = text.split(&separator);
        text.push('b');
        separator.push('b');
    }

    fn accounted_names() -> BTreeSet<String> {
        (Self::PROBES.iter().map(|(name, _)| *name))
            .chain(Self::NATIVES_THAT_BORROW_NOTHING)
            .map(str::to_string)
            .collect()
    }

    fn of_the_prelude() -> Self {
        let mut sources = SourceMap::default();
        let entry = sources.add("fixture", "(defn main ())");
        let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
        let program = Expander::new(&mut sources, module_sources)
            .expand(ModulePath::new("fixture"), entry)
            .expect("the source expands");
        Self { program }
    }

    fn natives_that_build_an_iterator(&self) -> BTreeSet<String> {
        let items = self.program.modules.iter().flat_map(|module| &module.items);
        items
            .filter_map(|item| Self::defined_template(&item.kind))
            .filter(|template| self.gives_an_iterator(&template.type_expr))
            .filter_map(|template| template.native.as_ref())
            .map(|native: &Native| native.name().to_string())
            .collect()
    }

    fn defined_template(kind: &ItemKind) -> Option<&RustTemplate> {
        let ItemKind::Def(_, value) = kind else {
            return None;
        };
        let value: &Expr = value;
        match value.kind() {
            ExprKind::Leaf(Leaf::Rust(template)) => Some(template),
            _ => None,
        }
    }

    fn gives_an_iterator(&self, ty: &TypeExpr) -> bool {
        match ty.kind() {
            TypeExprKind::Where(_, body) => self.gives_an_iterator(body),
            TypeExprKind::Function(_, _, result) => self.mentions_an_iterator(result),
            _ => false,
        }
    }

    fn mentions_an_iterator(&self, ty: &TypeExpr) -> bool {
        match ty.kind() {
            TypeExprKind::Named(binding, arguments) => {
                self.is_the_iterator(*binding)
                    || arguments.iter().any(|part| self.mentions_an_iterator(part))
            }
            TypeExprKind::Reference(_, _, place) => self.mentions_an_iterator(place),
            _ => false,
        }
    }

    fn is_the_iterator(&self, binding: BindingId) -> bool {
        self.program.bindings.get(binding).name() == Self::ITERATOR
    }
}

#[test]
fn each_prelude_iterator_has_a_rustc_probe() {
    assert_eq!(
        PreludeIteratorAudit::of_the_prelude().natives_that_build_an_iterator(),
        PreludeIteratorAudit::accounted_names()
    );
}

#[test]
fn each_probed_iterator_reads_no_borrow_when_it_drops() {
    for (_, probe) in PreludeIteratorAudit::PROBES {
        probe();
    }
}
