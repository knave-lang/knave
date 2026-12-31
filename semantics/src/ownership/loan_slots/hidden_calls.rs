use crate::core::BindingId;
use crate::types::{GenericId, Type, TypeDeclarations};

pub struct HiddenCalls<'p> {
    types: &'p TypeDeclarations,
}

impl<'p> HiddenCalls<'p> {
    pub fn new(types: &'p TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn arguments_in<'t>(&self, ty: &'t Type) -> Vec<&'t Type> {
        let mut found = Vec::new();
        self.collect(ty, &mut found);
        found
    }

    fn collect<'t>(&self, ty: &'t Type, found: &mut Vec<&'t Type>) {
        match ty {
            Type::Named(owner, arguments) => {
                for (index, argument) in arguments.iter().enumerate() {
                    if self.reaches_a_function((*owner, index), &mut Vec::new()) {
                        found.push(argument);
                    } else {
                        self.collect(argument, found);
                    }
                }
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.collect(inner, found),
            _ => {}
        }
    }

    fn reaches_a_function(
        &self,
        (owner, index): (BindingId, usize),
        visited: &mut Vec<(BindingId, usize)>,
    ) -> bool {
        if visited.contains(&(owner, index)) {
            return false;
        }
        let Some((parameter, stored)) = self.stored_beside_the_parameter(owner, index) else {
            return false;
        };
        visited.push((owner, index));
        (stored.into_iter()).any(|part| self.gives_to_a_function(part, parameter, visited))
    }

    fn stored_beside_the_parameter(
        &self,
        owner: BindingId,
        index: usize,
    ) -> Option<(GenericId, Vec<&'p Type>)> {
        if let Some(definition) = self.types.structs().get(owner) {
            let stored = definition.fields.iter().map(|(_, field)| field).collect();
            return Some((definition.params.get(index)?.id, stored));
        }
        let definition = self.types.enums().get(owner)?;
        let stored = definition.payload_types().collect();
        Some((definition.params.get(index)?.id, stored))
    }

    fn gives_to_a_function(
        &self,
        stored: &Type,
        parameter: GenericId,
        visited: &mut Vec<(BindingId, usize)>,
    ) -> bool {
        match stored {
            Type::Function(..) => stored.mentions(parameter),
            Type::Named(owner, arguments) => {
                arguments.iter().enumerate().any(|(index, argument)| {
                    self.gives_to_a_function(argument, parameter, visited)
                        || (argument.mentions(parameter)
                            && self.reaches_a_function((*owner, index), visited))
                })
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                self.gives_to_a_function(inner, parameter, visited)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HiddenCalls;
    use crate::ownership::lambda_source::LambdaSource;

    struct HiddenFixture;

    impl HiddenFixture {
        const TURNER: &str = "(defstruct (turner a b)\n  :kept b\n  :turn (fn (a) unit))";

        fn hidden_arguments(declarations: &str, held: &str) -> usize {
            let source = LambdaSource::new(&format!(
                "{declarations}\n(defn main ()\n  (local f (rust \"f\" (fn ({held}) unit))))"
            ));
            let types = source.program().declarations.types();
            HiddenCalls::new(types)
                .arguments_in(
                    (source.bound("f").ty.parts().next()).expect("a function takes a parameter"),
                )
                .len()
        }
    }

    #[test]
    fn a_struct_hides_the_argument_that_its_function_takes() {
        let hidden = HiddenFixture::hidden_arguments(HiddenFixture::TURNER, "(turner i64 string)");
        assert_eq!(hidden, 1);
    }

    #[test]
    fn a_type_that_stores_no_function_hides_no_argument() {
        assert_eq!(
            HiddenFixture::hidden_arguments("(defstruct (held a)\n  :kept a)", "(held i64)"),
            0
        );
    }

    #[test]
    fn a_struct_hides_what_the_struct_it_stores_hides() {
        let declarations = format!(
            "{}\n(defstruct (outer a b)\n  :first b\n  :inner (option (turner a b)))",
            HiddenFixture::TURNER
        );
        let hidden = HiddenFixture::hidden_arguments(&declarations, "(ref (outer i64 string))");
        assert_eq!(hidden, 1);
    }

    #[test]
    fn a_struct_hides_what_the_struct_it_borrows_hides() {
        let declarations = format!(
            "{}\n(defstruct (outer a b)\n  :first b\n  :inner (ref (turner a b)))",
            HiddenFixture::TURNER
        );
        let hidden = HiddenFixture::hidden_arguments(&declarations, "(outer i64 string)");
        assert_eq!(hidden, 1);
    }

    #[test]
    fn a_variant_hides_the_argument_that_its_function_takes() {
        let hidden = HiddenFixture::hidden_arguments(
            "(defenum (step a b)\n  (call (fn (a) unit))\n  (stop b)\n  (again (box (step a b))))",
            "(step i64 string)",
        );
        assert_eq!(hidden, 1);
    }
}
