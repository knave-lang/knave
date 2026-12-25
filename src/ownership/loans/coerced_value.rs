use super::passed_value::PassedValue;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind};

pub struct CoercedValue<'w> {
    value: &'w TypedExpr,
}

impl<'w> CoercedValue<'w> {
    pub fn of(value: &'w TypedExpr) -> Self {
        Self { value }
    }

    pub fn dropped_references(&self) -> usize {
        self.types_before_coercion()
            .into_iter()
            .map(|before| PassedValue::references_left_by(&self.value.ty, before))
            .min()
            .unwrap_or_default()
    }

    fn types_before_coercion(&self) -> Vec<&'w Type> {
        match &self.value.kind {
            TypedExprKind::Control(control) => {
                control.results().iter().map(|result| &result.ty).collect()
            }
            TypedExprKind::Deref(reference) => vec![reference.ty.referent()],
            _ => self.called_result().into_iter().collect(),
        }
    }

    fn called_result(&self) -> Option<&'w Type> {
        match &PassedCall::of(self.value)?.callee.ty {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CoercedValue;
    use crate::ownership::lambda_source::LambdaSource;

    struct CoercedFixture {
        source: LambdaSource,
    }

    impl CoercedFixture {
        const SOURCE: &str = "
            (defn parts (text) (the (vec (ref str)) (collect (split text \",\"))))
            (defn main ()
              (local text \"a,b\")
              (local (block (ref str)) (do (println 1) (at (parts text) 0)))
              (local (branch (ref str)) (if (> (len text) 1) (at (parts text) 0) (at (parts text) 1)))
              (local (call (ref str)) (unwrap (get (parts text) 0)))
              (local element (at (parts text) 0))
              (local copied (deref element))
              (local (dereferenced (ref str)) (deref (ref element)))
              (println block branch call element copied dereferenced))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::SOURCE),
            }
        }

        fn dropped(&self, local: &str) -> usize {
            CoercedValue::of(self.source.bound(local)).dropped_references()
        }
    }

    #[test]
    fn a_value_drops_the_references_that_its_place_does_not_have() {
        let fixture = CoercedFixture::new();
        for local in ["block", "branch", "call", "dereferenced"] {
            assert_eq!(fixture.dropped(local), 1, "{local}");
        }
    }

    #[test]
    fn a_value_that_keeps_its_type_drops_none() {
        let fixture = CoercedFixture::new();
        for local in ["text", "element", "copied"] {
            assert_eq!(fixture.dropped(local), 0, "{local}");
        }
    }
}
