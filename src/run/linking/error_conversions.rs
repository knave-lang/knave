use crate::run::error_conversion::ErrorConversion;
use crate::types::{TryErrorConversion, Type, TypedProgram};

pub struct ErrorConversions<'p> {
    program: &'p TypedProgram,
}

impl<'p> ErrorConversions<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn conversion(
        &self,
        conversion: TryErrorConversion,
        propagated: &Type,
        returned: &Type,
    ) -> Option<ErrorConversion> {
        match conversion {
            TryErrorConversion::Identity => Some(ErrorConversion::Identity),
            TryErrorConversion::Converted => self.wrapping(propagated, returned),
        }
    }

    fn wrapping(&self, propagated: &Type, returned: &Type) -> Option<ErrorConversion> {
        let error = self.error(propagated)?;
        let Type::Named(target, _) = self.error(returned)? else {
            return None;
        };
        (self.program.conversions.iter())
            .find(|known| {
                known.enum_binding == target && known.error.without_written_lifetimes() == error
            })
            .map(|known| ErrorConversion::Wrapped {
                variant: known.variant,
            })
    }

    fn error(&self, result: &Type) -> Option<Type> {
        (self.program.declarations.types().enums())
            .result_error(result)
            .map(Type::without_written_lifetimes)
    }
}
