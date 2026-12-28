use super::coerced_references::CoercedReferences;
use crate::core::BindingId;
use crate::types::{EnumCases, Type, TypedExpr, TypedProgram};

pub struct DeclaredParts<'p> {
    program: &'p TypedProgram,
    cases: EnumCases<'p>,
}

impl<'p> DeclaredParts<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            cases: EnumCases::new(program.declarations.types(), &program.bindings),
        }
    }

    pub fn coerced_into_the_field(
        &self,
        (structure, name): (BindingId, &str),
        value: &TypedExpr,
    ) -> CoercedReferences {
        let structs = self.program.declarations.types().structs();
        let declared = (structs.get(structure)).and_then(|definition| definition.field(name));
        Self::coerced_into(declared, value)
    }

    pub fn coerced_into_the_payload(
        &self,
        (variant, position): (BindingId, usize),
        value: &TypedExpr,
    ) -> CoercedReferences {
        let case = self.cases.case(variant).map(|(_, case)| case);
        let declared = case.and_then(|case| case.payload_types().get(position).copied());
        Self::coerced_into(declared, value)
    }

    fn coerced_into(declared: Option<&Type>, value: &TypedExpr) -> CoercedReferences {
        match declared {
            Some(declared) if Self::is_a_known_reference(declared) => {
                CoercedReferences::between(&value.ty, declared)
            }
            _ => CoercedReferences::NONE,
        }
    }

    fn is_a_known_reference(declared: &Type) -> bool {
        declared.is_reference() && !matches!(declared.innermost_referent(), Type::Generic(_))
    }
}
