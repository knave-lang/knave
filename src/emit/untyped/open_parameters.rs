use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::fixed_type_arguments::FixedTypeArguments;
use super::literal_suffixes::LiteralSuffixes;
use super::open_functions::{OpenFunction, OpenFunctions};
use super::rust_type_rules::RustTypeRules;
use super::untyped_values::UntypedValues;
use crate::emit::generic_callees::GenericCallees;
use crate::emit::place::Place;
use crate::types::{GenericId, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::emit) struct OpenParameters<'a> {
    functions: &'a OpenFunctions,
    untyped: UntypedValues<'a>,
}

impl<'a> OpenParameters<'a> {
    pub(in crate::emit) fn in_function(
        function: &'a TypedExpr,
        callees: &'a GenericCallees<'a>,
        suffixes: &'a LiteralSuffixes,
    ) -> Self {
        Self {
            functions: callees.open_functions(),
            untyped: UntypedValues::new(RustTypeRules::new(
                function,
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
        let from_literals = function.from_literals().iter().copied();
        let mut open: FxHashSet<GenericId> = match place {
            Place::Open => from_literals.collect(),
            Place::Passed => from_literals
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
            Place::Coerced => !function.are_the_whole_result(),
            Place::Opaque => !function.hold_a_function(&named.ty),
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
        if passes_a_function && self.functions.any_is_from_literals() {
            self.untyped.type_arguments_fixed_in(expr)
        } else {
            FixedTypeArguments::default()
        }
    }
}
