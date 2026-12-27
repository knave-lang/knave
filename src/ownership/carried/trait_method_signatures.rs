use super::CalledSignature;
use crate::core::BindingId;
use crate::ownership::signature_ties::SignatureTies;
use crate::ownership::signatures::{
    MethodElisions, MethodSignature, SharedLifetimes, TraitMethodElisions,
};
use crate::types::{
    DefinitionLookup, ReceiverKind, TypedDefinition, TypedProgram, TypedTraitMethod,
};

pub struct TraitMethodSignatures<'p> {
    program: &'p TypedProgram,
    definitions: &'p dyn DefinitionLookup<'p>,
    elisions: TraitMethodElisions,
}

impl<'p> TraitMethodSignatures<'p> {
    const RECEIVER: usize = 0;

    pub fn new(program: &'p TypedProgram, definitions: &'p dyn DefinitionLookup<'p>) -> Self {
        Self {
            program,
            definitions,
            elisions: TraitMethodElisions::new(program),
        }
    }

    pub fn of(&self, method: BindingId) -> Option<CalledSignature<'p>> {
        let declared = self.declared(method)?;
        let definition = self.definitions.definition(declared.declaration())?;
        let ties = self.ties(declared, definition);
        CalledSignature::of_function(self.program, definition, ties)
    }

    fn declared(&self, method: BindingId) -> Option<&'p TypedTraitMethod> {
        let info = self.program.declarations.traits().methods().get(&method)?;
        let name = self.program.bindings.get(method).name();
        self.program.declared_trait_method(info.trait_binding, name)
    }

    fn ties(&self, declared: &TypedTraitMethod, definition: &TypedDefinition) -> SignatureTies {
        let lifetimes = MethodElisions::new(self.program, self.definitions, &self.elisions)
            .lifetimes(declared.binding);
        let method = MethodSignature {
            definition,
            ty: &definition.value.ty,
            receiver: declared.receiver,
        };
        if SharedLifetimes::new(self.program).is_named_by_method(&method, &lifetimes) {
            let parameters = definition.scheme.body.parameters().unwrap_or_default();
            SignatureTies::Named(
                (0..parameters.len())
                    .filter(|position| !lifetimes.keeps_own_lifetime(*position))
                    .collect(),
            )
        } else {
            Self::elided_ties(declared.receiver)
        }
    }

    fn elided_ties(receiver: Option<ReceiverKind>) -> SignatureTies {
        match receiver {
            Some(ReceiverKind::Shared | ReceiverKind::Mutable) => {
                SignatureTies::Named([Self::RECEIVER].into_iter().collect())
            }
            Some(ReceiverKind::Owned) | None => SignatureTies::Elided,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TraitMethodSignatures;
    use crate::core::BindingId;
    use crate::ownership::FollowedArgument;
    use crate::ownership::OwnershipChecker;
    use crate::types::{DefinitionTable, InstantiationReport, TypedProgramFixture};

    struct MethodFixture {
        typed: TypedProgramFixture,
    }

    impl MethodFixture {
        const TAKEN_BY_VALUE: &'static str = "(fn (self (ref str) (ref str)) (ref str))";
        const WITHOUT_A_RECEIVER: &'static str = "(fn ((ref str) (vec self) (ref str)) (ref str))";
        const WITH_ANOTHER_RESULT: &'static str = "(fn ((ref self) (ref str) (ref str)) int)";

        fn new(method: &str) -> Self {
            let mut typed = TypedProgramFixture::new(&format!(
                "(defstruct page :size int)
                 (deftrait shown (called {method}))
                 (defn main ())"
            ));
            OwnershipChecker::check(typed.program_mut(), &InstantiationReport::default())
                .expect("the source checks");
            Self { typed }
        }

        fn untied(method: &str) -> Vec<usize> {
            let fixture = Self::new(method);
            let program = fixture.typed.program();
            let definitions = DefinitionTable::of(program);
            let methods = program.declarations.traits().methods();
            let called = (0..)
                .map(BindingId::from_index)
                .filter(|binding| program.bindings.get(*binding).name() == "called")
                .find(|binding| methods.get(binding).is_some())
                .expect("the trait declares the method");
            let signature = TraitMethodSignatures::new(program, &definitions)
                .of(called)
                .expect("the method has a signature");
            (0..3)
                .filter(|position| FollowedArgument::whole(&signature, *position).is_untied())
                .collect()
        }
    }

    #[test]
    fn a_result_without_a_lifetime_borrows_from_a_borrowed_receiver_alone() {
        for method in [
            "(fn ((ref self) (ref str) (ref str)) (ref str))",
            "(fn ((mut self) (ref str) (ref str)) (ref str))",
        ] {
            assert_eq!(MethodFixture::untied(method), [1, 2], "{method}");
        }
    }

    #[test]
    fn a_result_without_a_borrow_unties_every_argument() {
        let method = MethodFixture::WITH_ANOTHER_RESULT;
        assert_eq!(MethodFixture::untied(method), [0, 1, 2]);
    }

    #[test]
    fn a_method_without_a_borrowed_receiver_ties_the_borrowed_arguments() {
        assert_eq!(MethodFixture::untied(MethodFixture::TAKEN_BY_VALUE), [0]);
        assert_eq!(
            MethodFixture::untied(MethodFixture::WITHOUT_A_RECEIVER),
            [1]
        );
    }

    #[test]
    fn a_default_body_that_returns_an_argument_unties_the_rest() {
        let method = "(fn ((ref self) (ref str) (ref str)) (ref str)) (subs argument-2 0 1)";
        assert_eq!(MethodFixture::untied(method), [0, 1]);
    }
}
