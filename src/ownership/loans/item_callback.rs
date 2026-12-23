use crate::types::{Type, TypedBinder, TypedLambda};

pub struct ItemCallback<'w> {
    lambda: &'w TypedLambda,
}

impl<'w> ItemCallback<'w> {
    pub fn new(lambda: &'w TypedLambda) -> Self {
        Self { lambda }
    }

    pub fn coerced_layers(&self) -> isize {
        let dropped = match self.lambda.wraps.as_ref().map(|wrapped| &wrapped.ty) {
            Some(Type::Function(_, parameters, _)) => {
                Self::fewest_layers_dropped(&self.lambda.params, parameters)
            }
            _ => 0,
        };
        isize::try_from(dropped).expect("a type has few reference layers")
    }

    fn fewest_layers_dropped(passed: &[TypedBinder], parameters: &[Type]) -> usize {
        passed
            .iter()
            .map(|binder| binder.ty.reference_depth())
            .zip(parameters.iter().map(Type::reference_depth))
            .map(|(passed, kept)| passed.saturating_sub(kept))
            .min()
            .unwrap_or(0)
    }
}
