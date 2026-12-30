use rustc_hash::FxHashSet;

use super::implemented_methods::ImplementedMethods;
use crate::core::BindingId;
use crate::types::{ReceiverKind, TypedProgram};

const RECEIVER: usize = 0;

pub struct MethodLenders<'p> {
    program: &'p TypedProgram,
    methods: ImplementedMethods<'p>,
}

impl<'p> MethodLenders<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            methods: ImplementedMethods::new(program),
        }
    }

    pub fn positions_of(&self, method: BindingId) -> Option<FxHashSet<usize>> {
        let lifetimes = self.program.ownership.method_lifetimes.of(method);
        if lifetimes.shares_lifetime() {
            return Some(lifetimes.sharing_positions().clone());
        }
        match self.methods.receiver(method)? {
            ReceiverKind::Shared | ReceiverKind::Mutable => Some(FxHashSet::from_iter([RECEIVER])),
            ReceiverKind::Owned => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::{MethodLenders, RECEIVER};
    use crate::typed_fixtures::TypedSource;
    use crate::types::TypedProgram;

    struct MethodFixture {
        program: TypedProgram,
    }

    impl MethodFixture {
        fn with_receiver(receiver: &str) -> Self {
            let source = format!(
                "(defstruct label :name string)
                (deftrait named (name-of (fn ({receiver}) (ref str))))
                (impl named label (name-of (self) \"kept\"))
                (defn main () (println (:name (->label (str \"a\")))))"
            );
            Self {
                program: TypedSource::expand(&source).typed(),
            }
        }

        fn lent_positions(&self) -> Option<FxHashSet<usize>> {
            let mut declared = (self.program.declarations.traits().methods()).method_bindings();
            let method = declared
                .find(|method| self.program.bindings.get(*method).name() == "name-of")
                .expect("the trait declares the method");
            MethodLenders::new(&self.program).positions_of(method)
        }
    }

    #[test]
    fn a_borrowed_receiver_lends_the_result() {
        let fixture = MethodFixture::with_receiver("(ref self)");
        assert_eq!(
            fixture.lent_positions(),
            Some(FxHashSet::from_iter([RECEIVER]))
        );
    }

    #[test]
    fn an_owned_receiver_lends_nothing() {
        let fixture = MethodFixture::with_receiver("self");
        assert_eq!(fixture.lent_positions(), None);
    }
}
