use rustc_hash::FxHashMap;

use crate::core::{BindingId, ClosureKind};
use crate::diagnostic::Diagnostic;
use crate::types::ty::{Scheme, Type};

#[derive(Default)]
pub(in crate::types) struct ComponentSignatures {
    lowered: FxHashMap<BindingId, Scheme>,
    refusals: FxHashMap<BindingId, Diagnostic>,
}

impl ComponentSignatures {
    pub(in crate::types) fn record_lowered(&mut self, binding: BindingId, scheme: Scheme) {
        self.lowered.insert(binding, scheme);
    }

    pub(in crate::types) fn record_refusal(&mut self, binding: BindingId, refusal: &Diagnostic) {
        self.refusals.insert(binding, refusal.clone());
    }

    pub(in crate::types) fn get(&self, binding: BindingId) -> Option<&Scheme> {
        self.lowered.get(&binding)
    }

    pub(in crate::types) fn writes_function_result(&self, binding: BindingId) -> bool {
        self.get(binding).is_some_and(|signature| {
            matches!(
                &signature.body,
                Type::Function(_, _, result)
                    if matches!(result.as_ref(), Type::Function(kind, _, _) if *kind != ClosureKind::Fn)
            )
        })
    }

    pub(in crate::types) fn most_params(&self) -> usize {
        (self.lowered.values())
            .map(|scheme| scheme.params.len())
            .max()
            .unwrap_or_default()
    }

    pub(in crate::types) fn unrepeated(
        &self,
        binding: BindingId,
        problem: Diagnostic,
    ) -> Option<Diagnostic> {
        (!self.repeats_refusal(binding, &problem)).then_some(problem)
    }

    fn repeats_refusal(&self, binding: BindingId, problem: &Diagnostic) -> bool {
        self.refusals.get(&binding).is_some_and(|refusal| {
            refusal.code() == problem.code() && refusal.title() == problem.title()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ComponentSignatures;
    use crate::core::{BindingId, ClosureKind};
    use crate::types::ty::{GenericId, GenericParam, Scheme, Type};

    const MEMBER: BindingId = BindingId::from_index(0);

    struct WrittenSignature;

    impl WrittenSignature {
        fn returning(result: Type) -> ComponentSignatures {
            let mut signatures = ComponentSignatures::default();
            let body = Self::function(ClosureKind::Fn, result);
            signatures.record_lowered(MEMBER, Scheme::monomorphic(body));
            signatures
        }

        fn with_type_parameters(count: usize) -> Scheme {
            let parameter = |index| GenericParam {
                id: GenericId::new(index),
                name: "a".into(),
                bounds: Vec::new(),
            };
            Scheme {
                params: (0..count).map(parameter).collect(),
                ..Scheme::monomorphic(Type::unit())
            }
        }

        fn function(kind: ClosureKind, result: Type) -> Type {
            Type::Function(kind, Vec::new(), Box::new(result))
        }
    }

    #[test]
    fn a_written_result_of_another_closure_kind_is_a_function_result() {
        let result = WrittenSignature::function(ClosureKind::FnMut, Type::unit());
        assert!(WrittenSignature::returning(result).writes_function_result(MEMBER));
    }

    #[test]
    fn a_written_result_of_the_plain_closure_kind_is_no_function_result() {
        let result = WrittenSignature::function(ClosureKind::Fn, Type::unit());
        assert!(!WrittenSignature::returning(result).writes_function_result(MEMBER));
    }

    #[test]
    fn a_written_result_that_is_no_function_is_no_function_result() {
        assert!(!WrittenSignature::returning(Type::unit()).writes_function_result(MEMBER));
    }

    #[test]
    fn an_unwritten_signature_has_no_function_result() {
        assert!(!ComponentSignatures::default().writes_function_result(MEMBER));
    }

    #[test]
    fn the_most_type_parameters_of_a_signature_are_counted() {
        let mut signatures = ComponentSignatures::default();
        for (member, count) in [(0, 1), (1, 3), (2, 2)] {
            let scheme = WrittenSignature::with_type_parameters(count);
            signatures.record_lowered(BindingId::from_index(member), scheme);
        }
        assert_eq!(signatures.most_params(), 3);
    }
}
