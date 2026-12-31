use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::emit::function_types::FunctionTypes;
use crate::emit::open_instantiation::OpenInstantiation;
use crate::emit::place::Place;
use crate::emit::untyped::{FixedTypeArguments, OpenFunction, OpenParameters};
use crate::source::Span;
use crate::types::{GenericId, PassedCall, TypedArgument, TypedExpr};

pub(super) struct FoundInstantiations<'a> {
    open_parameters: OpenParameters<'a>,
    fixed_by_call: FixedTypeArguments,
    functions: FxHashMap<Span, OpenInstantiation>,
}

impl<'a> FoundInstantiations<'a> {
    pub(super) fn new(open_parameters: OpenParameters<'a>) -> Self {
        Self {
            open_parameters,
            fixed_by_call: FixedTypeArguments::default(),
            functions: FxHashMap::default(),
        }
    }

    pub(super) fn into_functions(self) -> FxHashMap<Span, OpenInstantiation> {
        self.functions
    }

    pub(super) fn enter_call(
        &mut self,
        expr: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> FixedTypeArguments {
        let fixed = (self.open_parameters).fixed_beside_the_functions_in(expr, arguments);
        std::mem::replace(&mut self.fixed_by_call, fixed)
    }

    pub(super) fn return_to(&mut self, outer: FixedTypeArguments) {
        self.fixed_by_call = outer;
    }

    pub(super) fn add_value(
        &mut self,
        named: &TypedExpr,
        place: Place,
        function_types: FunctionTypes,
    ) {
        let open = (self.open_parameters).of_value(named, place, &self.fixed_by_call);
        self.add(named.span, open, function_types);
    }

    pub(super) fn add_call(
        &mut self,
        call: &PassedCall,
        place: Place,
        function_types: FunctionTypes,
    ) {
        let open = (self.open_parameters).of_call(call.callee, place, call.arguments);
        self.add(call.callee.span, open, function_types);
    }

    fn add(
        &mut self,
        named: Span,
        open: Option<(Rc<OpenFunction>, FxHashSet<GenericId>)>,
        function_types: FunctionTypes,
    ) {
        if let Some((function, parameters)) = open {
            let instantiation = OpenInstantiation::new(function, parameters, function_types);
            self.functions.insert(named, instantiation);
        }
    }
}
