use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use super::empty_holders::EmptyHolders;
use super::shape_bindings::ShapeBindings;
use super::shape_pair::ShapePair;
use crate::ownership::closure_results::ClosureResults;
use crate::types::{OpaqueTypes, Type, TypedExpr};

pub struct StoredFunctions<'p, 'd> {
    opaque_types: OpaqueTypes<'d>,
    empty_holders: EmptyHolders<'d>,
    returned: ClosureShape<'p>,
}

impl<'p, 'd> StoredFunctions<'p, 'd> {
    pub fn new(results: ClosureResults<'d>, returned: ClosureShape<'p>) -> Self {
        Self {
            opaque_types: OpaqueTypes::new(results.program().declarations.types().rust_types()),
            empty_holders: EmptyHolders::new(results),
            returned,
        }
    }

    pub fn may_enter_in(&self, argument: &TypedExpr) -> bool {
        !self.empty_holders.include(argument)
    }

    pub fn kept(&self, shape: &ClosureShape<'p>, parameter: &Type) -> ClosureShape<'p> {
        let declared = ShapeBindings::new(self.returned.clone()).instantiate(parameter);
        if self.returns_an_unnamed_type(parameter) {
            return declared;
        }
        let pointers = Self::pointers_in(shape);
        ShapePair::new(&pointers, &declared)
            .filled()
            .unwrap_or(pointers)
    }

    fn returns_an_unnamed_type(&self, held: &Type) -> bool {
        match held {
            Type::Function(_, _, result) => {
                result.holds_function() || self.opaque_types.occur_in(result)
            }
            _ => (held.parts().into_iter()).any(|part| self.returns_an_unnamed_type(part)),
        }
    }

    fn pointers_in(shape: &ClosureShape<'p>) -> ClosureShape<'p> {
        match shape {
            ClosureShape::Function(function) if function.joins_a_stored_function() => {
                ClosureShape::Function(ClosureIdentity::StoredFunction)
            }
            ClosureShape::Holder(owner, parts) => {
                ClosureShape::holder(*owner, parts.iter().map(Self::pointers_in).collect())
            }
            _ => ClosureShape::Unknown,
        }
    }
}
