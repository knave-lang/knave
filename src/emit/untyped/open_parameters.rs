use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::fixed_type_arguments::FixedTypeArguments;
use super::literal_suffixes::LiteralSuffixes;
use super::open_functions::{OpenFunction, OpenFunctions};
use super::rust_type_rules::RustTypeRules;
use super::untyped_values::UntypedValues;
use crate::emit::generic_callees::GenericCallees;
use crate::emit::place::Place;
use crate::types::stated_types::LocalSources;
use crate::types::{GenericId, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::emit) struct OpenParameters<'a> {
    functions: &'a OpenFunctions,
    untyped: UntypedValues<'a>,
}

impl<'a> OpenParameters<'a> {
    pub(in crate::emit) fn in_function(
        sources: &'a LocalSources<'_>,
        callees: &'a GenericCallees<'a>,
        suffixes: &'a LiteralSuffixes,
    ) -> Self {
        Self {
            functions: callees.open_functions(),
            untyped: UntypedValues::new(RustTypeRules::new(
                sources,
                (callees.program(), callees.plan()),
                suffixes,
            )),
        }
    }

    pub(in crate::emit) fn of_call(
        &self,
        named: &TypedExpr,
        place: Place,
        arguments: &[TypedArgument],
    ) -> Option<(Rc<OpenFunction>, FxHashSet<GenericId>)> {
        let function = self.function(named)?;
        let open = if Self::states_the_result(place, function, named) {
            function.open_beside_a_stated_result(arguments, &self.untyped)
        } else {
            function.open_beside_an_open_result(arguments, &self.untyped)
        };
        (!open.is_empty()).then(|| (function.clone(), open))
    }

    pub(in crate::emit) fn of_value(
        &self,
        named: &TypedExpr,
        place: Place,
        fixed: &FixedTypeArguments,
    ) -> Option<(Rc<OpenFunction>, FxHashSet<GenericId>)> {
        let function = self.function(named)?;
        let literal_parameters = function.literal_parameters().iter().copied();
        let mut open: FxHashSet<GenericId> = match place {
            Place::Open => literal_parameters.collect(),
            Place::Passed => literal_parameters
                .filter(|parameter| !fixed.include(named, *parameter))
                .collect(),
            Place::Stated | Place::Coerced | Place::Opaque => FxHashSet::default(),
        };
        if !Self::states_the_result(place, function, named) {
            open.extend(function.in_result_only());
        }
        (!open.is_empty()).then(|| (function.clone(), open))
    }

    fn function(&self, named: &TypedExpr) -> Option<&Rc<OpenFunction>> {
        match named.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => self.functions.get(binding),
            _ => None,
        }
    }

    fn states_the_result(place: Place, function: &OpenFunction, named: &TypedExpr) -> bool {
        match place {
            Place::Stated => true,
            Place::Coerced => !function.returns_a_bare_type_parameter(),
            Place::Opaque => !function.result_only_arguments_hold_a_function(&named.ty),
            Place::Passed | Place::Open => false,
        }
    }

    pub(in crate::emit) fn fixed_beside_the_functions_in(
        &self,
        expr: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> FixedTypeArguments {
        let passes_a_function =
            (arguments.iter()).any(|argument| argument.value.ty.holds_function());
        if passes_a_function && self.functions.any_has_literal_parameters() {
            self.untyped.type_arguments_fixed_in(expr)
        } else {
            FixedTypeArguments::default()
        }
    }
}
