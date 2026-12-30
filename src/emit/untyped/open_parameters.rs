use std::rc::Rc;

use rustc_hash::FxHashSet;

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

    pub(in crate::emit) fn of(
        &self,
        named: &TypedExpr,
        place: Place,
        arguments: &[TypedArgument],
    ) -> Option<(Rc<OpenFunction>, FxHashSet<GenericId>)> {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = named.kind else {
            return None;
        };
        let function = self.functions.get(binding)?;
        let states_result = match place {
            Place::Stated => true,
            Place::Coerced => !function.are_the_whole_result(),
            Place::Opaque => !function.hold_a_function(&named.ty),
            Place::Open => false,
        };
        let open = if states_result {
            function.open_beside_a_stated_result(arguments, &self.untyped)
        } else {
            function.open_beside_an_open_result(arguments, &self.untyped)
        };
        (!open.is_empty()).then(|| (function.clone(), open))
    }
}
