use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use crate::types::{OpaqueTypes, Type, TypedProgram};

pub struct StoredFunctions<'p, 'd> {
    opaque_types: OpaqueTypes<'d>,
    returned: ClosureShape<'p>,
}

impl<'p, 'd> StoredFunctions<'p, 'd> {
    pub fn new(program: &'d TypedProgram, returned: ClosureShape<'p>) -> Self {
        Self {
            opaque_types: OpaqueTypes::new(program.declarations.types().rust_types()),
            returned,
        }
    }

    pub fn kept(&self, shape: &ClosureShape<'p>, parameter: &Type) -> ClosureShape<'p> {
        if self.returns_an_unnamed_type(parameter) {
            self.kept_apart(shape)
        } else {
            self.kept_as_pointers(shape)
        }
    }

    fn returns_an_unnamed_type(&self, held: &Type) -> bool {
        match held {
            Type::Function(_, _, result) => {
                result.holds_function() || self.opaque_types.occur_in(result)
            }
            _ => (held.parts().into_iter()).any(|part| self.returns_an_unnamed_type(part)),
        }
    }

    fn kept_apart(&self, shape: &ClosureShape<'p>) -> ClosureShape<'p> {
        match shape {
            ClosureShape::Unknown => ClosureShape::Unknown,
            ClosureShape::Function(_) => self.returned.clone(),
            ClosureShape::Holder(owner, parts) => {
                let parts = parts.iter().map(|part| self.kept_apart(part));
                ClosureShape::holder(*owner, parts.collect())
            }
        }
    }

    fn kept_as_pointers(&self, shape: &ClosureShape<'p>) -> ClosureShape<'p> {
        match shape {
            ClosureShape::Function(function) if function.joins_a_stored_function() => {
                ClosureShape::Function(ClosureIdentity::StoredFunction)
            }
            ClosureShape::Holder(owner, parts) => {
                let parts = parts.iter().map(|part| self.kept_as_pointers(part));
                ClosureShape::holder(*owner, parts.collect())
            }
            shape => self.kept_apart(shape),
        }
    }
}
