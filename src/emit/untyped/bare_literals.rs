use super::fixed_type_arguments::FixedTypeArguments;
use super::literal_suffixes::LiteralSuffixes;
use super::rust_type_rules::RustTypeRules;
use crate::emit::generic_callees::GenericCallees;
use crate::source::Span;
use crate::types::TypedExpr;
use crate::types::stated_types::{LocalSources, StatedTypes};

pub(in crate::emit) struct BareLiterals<'a> {
    function: &'a TypedExpr,
    rules: StatedTypes<RustTypeRules<'a>>,
}

impl<'a> BareLiterals<'a> {
    pub(in crate::emit) fn in_function(
        sources: &'a LocalSources<'_>,
        callees: &GenericCallees<'a>,
        (suffixes, type_arguments): (&'a LiteralSuffixes, FixedTypeArguments),
    ) -> Self {
        let rules = RustTypeRules::new(sources, (callees.program(), callees.plan()), suffixes)
            .with_type_arguments(type_arguments);
        Self {
            function: sources.function(),
            rules: StatedTypes::new(rules),
        }
    }

    pub(in crate::emit) fn that_rust_would_misread(&self) -> Vec<Span> {
        self.rules.literals_left_open(self.function)
    }
}
