use rustc_hash::FxHashSet;

use crate::types::TypedExpr;

#[derive(Default)]
pub struct RehearsedCalls {
    callees: FxHashSet<*const TypedExpr>,
}

impl RehearsedCalls {
    pub fn admit(&mut self, callee: &TypedExpr) -> bool {
        self.callees.insert(std::ptr::from_ref(callee))
    }
}

#[cfg(test)]
mod tests {
    use super::RehearsedCalls;
    use crate::ownership::lambda_source::LambdaSource;

    #[test]
    fn a_call_is_admitted_once() {
        let source =
            LambdaSource::new("(defn main ()\n  (local a 1)\n  (local b 2)\n  (println a b))");
        let mut rehearsed = RehearsedCalls::default();
        assert!(rehearsed.admit(source.bound("a")));
        assert!(!rehearsed.admit(source.bound("a")));
        assert!(rehearsed.admit(source.bound("b")));
    }
}
