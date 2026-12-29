use crate::types::{PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLambda};

pub struct CallSite<'c> {
    call: PassedCall<'c>,
}

impl<'c> CallSite<'c> {
    pub fn new(call: PassedCall<'c>) -> Self {
        Self { call }
    }

    pub fn call(&self) -> PassedCall<'c> {
        self.call
    }

    pub fn repeated_lambda(&self) -> Option<&'c TypedLambda> {
        match &self.call.callee.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        }
    }

    pub fn callee(&self) -> &'c TypedExpr {
        self.call.callee
    }

    pub fn arguments(&self) -> &'c [TypedArgument] {
        self.call.arguments
    }

    pub fn parameter(&self, position: usize) -> Option<&'c Type> {
        self.call.parameter(position)
    }
}

#[cfg(test)]
mod tests {
    use super::CallSite;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::PassedCall;

    #[test]
    fn a_call_names_its_parameters_and_tells_a_repeated_lambda() {
        let source = LambdaSource::new(
            "(defn main ()\n  (local v (vec 1))\n  (local r (at v 0))\n  (local n (len v))\n  (println r n))",
        );
        let site = PassedCall::of(source.bound("r")).map(CallSite::new);
        let site = site.expect("the value is a call");
        assert!(
            site.parameter(0)
                .is_some_and(|parameter| parameter.is_reference())
        );
        assert!(site.parameter(2).is_none());
        assert!(site.repeated_lambda().is_none());
    }
}
