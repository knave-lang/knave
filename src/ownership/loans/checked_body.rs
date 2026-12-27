use crate::ownership::dropped_temporaries::DroppedTemporaries;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::unpromoted_values::UnpromotedValues;
use crate::types::TypedLambda;

pub struct CheckedBody<'p> {
    lambda: &'p TypedLambda,
    owner: ParameterOwner,
    functions: Vec<&'p TypedLambda>,
}

impl<'p> CheckedBody<'p> {
    pub fn function(lambda: &'p TypedLambda) -> Self {
        Self {
            lambda,
            owner: ParameterOwner::Function,
            functions: vec![lambda],
        }
    }

    pub fn closure(&self, lambda: &'p TypedLambda) -> Self {
        Self {
            lambda,
            owner: ParameterOwner::Closure,
            functions: self.functions.iter().copied().chain([lambda]).collect(),
        }
    }

    pub fn lambda(&self) -> &'p TypedLambda {
        self.lambda
    }

    pub fn owned_values(&self) -> OwnedValues<'p> {
        OwnedValues::new(self.lambda, self.owner)
    }

    pub fn dropped_temporaries(&self, unpromoted: UnpromotedValues<'p>) -> DroppedTemporaries<'p> {
        DroppedTemporaries::new(self.functions.clone(), unpromoted)
    }
}
