use knave_expand::mangle::NameMangler;
use knave_expand::rust_trait_path::RustTraitPath;

use super::user_rust::UserRust;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct IteratorCallees<'p> {
    program: &'p TypedProgram,
}

impl<'p> IteratorCallees<'p> {
    const ITERATOR: &'static str = "std::iter::Iterator";
    const METHODS_THAT_NEED_NO_OTHER_TRAIT: [&'static str; 56] = [
        "all",
        "any",
        "by_ref",
        "chain",
        "cloned",
        "cmp",
        "collect",
        "copied",
        "count",
        "enumerate",
        "eq",
        "filter",
        "filter_map",
        "find",
        "find_map",
        "flat_map",
        "flatten",
        "fold",
        "for_each",
        "fuse",
        "ge",
        "gt",
        "inspect",
        "is_sorted",
        "is_sorted_by",
        "is_sorted_by_key",
        "last",
        "le",
        "lt",
        "map",
        "map_while",
        "max",
        "max_by",
        "max_by_key",
        "min",
        "min_by",
        "min_by_key",
        "ne",
        "next",
        "nth",
        "partial_cmp",
        "partition",
        "peekable",
        "position",
        "product",
        "reduce",
        "scan",
        "size_hint",
        "skip",
        "skip_while",
        "step_by",
        "sum",
        "take",
        "take_while",
        "unzip",
        "zip",
    ];

    pub(super) fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn include(&self, callee: &TypedExpr) -> bool {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(name, _)) => self.include_method(name),
            TypedExprKind::Leaf(TypedLeaf::Rust(_)) => !self.user_rust().writes_template(callee),
            _ => false,
        }
    }

    fn include_method(&self, name: BindingId) -> bool {
        let traits = self.program.declarations.traits();
        (traits.methods().trait_defining(name)).is_some_and(|trait_binding| {
            self.is_iterator(trait_binding) && self.needs_no_other_trait(name)
        })
    }

    fn is_iterator(&self, trait_binding: BindingId) -> bool {
        let table = self.program.declarations.traits().table();
        table.get(trait_binding).is_some_and(|rust_trait| {
            RustTraitPath::from(rust_trait.path.as_ref()) == RustTraitPath::from(Self::ITERATOR)
        })
    }

    fn needs_no_other_trait(&self, method: BindingId) -> bool {
        let rust_name = NameMangler::value(self.program.bindings.get(method).name());
        Self::METHODS_THAT_NEED_NO_OTHER_TRAIT.contains(&rust_name.as_str())
    }

    fn user_rust(&self) -> UserRust<'p> {
        UserRust::of(self.program)
    }
}
