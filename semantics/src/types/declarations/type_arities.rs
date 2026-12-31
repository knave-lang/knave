use rustc_hash::FxHashMap;

use crate::core::{BindingId, CoreModule};
use crate::types::ty::Type;
use crate::types::unification::Unifier;

#[derive(Default)]
pub(in crate::types) struct TypeArities {
    arities: FxHashMap<BindingId, usize>,
}

impl TypeArities {
    const PROJECTION_ARITY: usize = 1;

    pub(in crate::types) fn record(&mut self, modules: &[CoreModule]) {
        for item in modules.iter().flat_map(|module| &module.items) {
            if let Some((binding, params)) = item.kind.declared_type() {
                let arity = params.iter().filter(|binder| !binder.lifetime).count();
                self.arities.insert(binding, arity);
            }
        }
    }

    pub(in crate::types) fn record_projection(&mut self, binding: BindingId) {
        self.arities.insert(binding, Self::PROJECTION_ARITY);
    }

    pub(in crate::types) fn fresh_arguments(
        &self,
        owner: BindingId,
        unifier: &mut Unifier,
    ) -> Vec<Type> {
        (0..self.arity(owner)).map(|_| unifier.fresh()).collect()
    }

    pub(in crate::types) fn arity(&self, binding: BindingId) -> usize {
        self.arities.get(&binding).copied().unwrap_or_default()
    }
}

#[cfg(test)]
impl Extend<(BindingId, usize)> for TypeArities {
    fn extend<I: IntoIterator<Item = (BindingId, usize)>>(&mut self, arities: I) {
        self.arities.extend(arities);
    }
}

#[cfg(test)]
mod tests {
    use super::TypeArities;
    use crate::typed_fixtures::TypedSource;
    use crate::types::unification::Unifier;

    struct RecordedFixture {
        source: TypedSource,
        arities: TypeArities,
    }

    impl RecordedFixture {
        fn record(text: &str) -> Self {
            let source = TypedSource::expand(text);
            let mut arities = TypeArities::default();
            arities.record(&source.program().modules);
            Self { source, arities }
        }

        const PAIRING: &str = "(defstruct (pairing left right)\n  :left left\n  :right right)\n";

        fn arity(&self, name: &str) -> usize {
            self.arities.arity(self.source.binding_named(name))
        }

        fn fresh_arguments(&self, name: &str) -> usize {
            let owner = self.source.binding_named(name);
            (self.arities.fresh_arguments(owner, &mut Unifier::default())).len()
        }
    }

    #[test]
    fn a_declared_type_takes_one_argument_per_type_parameter() {
        let fixture = RecordedFixture::record(RecordedFixture::PAIRING);
        assert_eq!(fixture.arity("pairing"), 2);
    }

    #[test]
    fn a_lifetime_parameter_takes_no_type_argument() {
        let fixture =
            RecordedFixture::record("(defstruct (view 'life item)\n  :item (ref 'life item))\n");
        assert_eq!(fixture.arity("view"), 1);
    }

    #[test]
    fn a_recorded_type_takes_a_fresh_argument_per_parameter() {
        let fixture = RecordedFixture::record(RecordedFixture::PAIRING);
        assert_eq!(fixture.fresh_arguments("pairing"), 2);
    }

    #[test]
    fn an_unrecorded_type_takes_no_arguments() {
        let fixture = RecordedFixture::record(RecordedFixture::PAIRING);
        assert_eq!(fixture.fresh_arguments("left"), 0);
    }
}
