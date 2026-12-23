use rustc_hash::FxHashSet;

use super::signature_ties::SignatureTies;
use super::tied_parts::TiedParts;
use crate::types::{GenericParam, Pipelines, Scheme, Type, TypedDefinition, TypedProgram};

pub struct UntiedArguments<'p> {
    program: &'p TypedProgram,
    pipelines: Pipelines<'p>,
}

impl<'p> UntiedArguments<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
        }
    }

    pub fn of_call_to(&self, definition: &TypedDefinition) -> FxHashSet<usize> {
        let Some(lambda) = definition.value.lambda_value() else {
            return self.of_written_type(&definition.scheme);
        };
        match SignatureTies::of(self.program, definition, lambda) {
            SignatureTies::Named(sharing) => (self.apart_from_the_result(&definition.scheme))
                .difference(&sharing)
                .copied()
                .collect(),
            SignatureTies::Elided => self.of_written_type(&definition.scheme),
        }
    }

    pub fn of_written_type(&self, scheme: &Scheme) -> FxHashSet<usize> {
        match &scheme.body {
            Type::Function(_, _, result) if self.program.borrow_lifetimes(result) == 0 => {
                self.apart_from_the_result(scheme)
            }
            _ => FxHashSet::default(),
        }
    }

    pub fn result_parts_that_carry(scheme: &Scheme, position: usize) -> Option<Vec<usize>> {
        let Type::Function(_, parameters, result) = &scheme.body else {
            return None;
        };
        let parameter = parameters.get(position)?;
        let Type::Named(_, parts) = result.as_ref() else {
            return None;
        };
        if !matches!(parameter, Type::Generic(_))
            || !scheme.lifetimes.is_empty()
            || Self::hides_a_link(scheme, parameters)
        {
            return None;
        }
        let carrying = parts
            .iter()
            .enumerate()
            .filter(|(_, part)| Self::contains(part, &|inner| inner == parameter));
        Some(carrying.map(|(index, _)| index).collect())
    }

    fn apart_from_the_result(&self, scheme: &Scheme) -> FxHashSet<usize> {
        let Type::Function(_, parameters, result) = &scheme.body else {
            return FxHashSet::default();
        };
        if self.hides_a_borrow(result)
            || Self::hides_a_link(scheme, parameters)
            || Self::ties_a_part(parameters, result)
            || (parameters.iter()).any(|parameter| self.may_store_an_unnamed_borrow(parameter))
        {
            return FxHashSet::default();
        }
        (0..parameters.len())
            .filter(|position| Self::is_apart(*position, parameters, result))
            .collect()
    }

    fn hides_a_borrow(&self, result: &Type) -> bool {
        self.pipelines.may_hold_a_closure(result)
            || Self::contains(result, &|part| matches!(part, Type::TraitObject(_)))
    }

    fn hides_a_link(scheme: &Scheme, parameters: &[Type]) -> bool {
        let is_function = |part: &Type| matches!(part, Type::Function(..));
        (scheme.params.iter()).any(Self::names_another_type)
            || (parameters.iter()).any(|parameter| Self::contains(parameter, &is_function))
    }

    fn may_store_an_unnamed_borrow(&self, parameter: &Type) -> bool {
        Self::contains(parameter, &|part| match part {
            Type::Ref(_, place) | Type::Mut(_, place) => self.program.borrow_lifetimes(place) > 0,
            _ => false,
        })
    }

    fn names_another_type(parameter: &GenericParam) -> bool {
        (parameter.bounds.iter()).any(|bound| bound.argument.is_some())
    }

    fn contains(ty: &Type, matches: &impl Fn(&Type) -> bool) -> bool {
        matches(ty) || (ty.parts().into_iter()).any(|part| Self::contains(part, matches))
    }

    fn ties_a_part(parameters: &[Type], result: &Type) -> bool {
        let tied = TiedParts::of(result);
        (parameters.iter()).any(|parameter| tied.ties_only_part_of(parameter))
    }

    fn is_apart(position: usize, parameters: &[Type], result: &Type) -> bool {
        let own = TiedParts::of(&parameters[position]);
        let others = parameters
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != position)
            .map(|(_, parameter)| parameter);
        others
            .chain(std::iter::once(result))
            .all(|other| !own.shares_a_source_with(other))
    }
}

#[cfg(test)]
mod tests {
    use super::UntiedArguments;
    use crate::ownership::OwnershipChecker;
    use crate::types::{TypedDefinition, TypedProgramFixture};

    struct UntiedFixture {
        typed: TypedProgramFixture,
    }

    impl UntiedFixture {
        fn new(source: &str) -> Self {
            let mut typed = TypedProgramFixture::new(&format!(
                "{source}
                 (defstruct label :text (ref str))
                 (deftrait drawn (draw (fn ((ref self)) int)))
                 (defn main ())"
            ));
            OwnershipChecker::check(typed.program_mut()).expect("the source checks");
            Self { typed }
        }

        fn definition(&self, name: &str) -> &TypedDefinition {
            let program = self.typed.program();
            (program.modules.iter())
                .flat_map(|module| &module.definitions)
                .find(|definition| program.bindings.get(definition.binding).name() == name)
                .expect("the source defines the name")
        }

        fn carrying(signature: &str) -> Option<Vec<usize>> {
            let source = format!("(def called (rust \"({{0}}, {{1}})\" {signature}))");
            let fixture = Self::new(&source);
            UntiedArguments::result_parts_that_carry(&fixture.definition("called").scheme, 0)
        }

        fn untied(source: &str) -> Vec<usize> {
            let fixture = Self::new(source);
            let untied = UntiedArguments::new(fixture.typed.program())
                .of_call_to(fixture.definition("called"));
            let mut positions: Vec<usize> = untied.into_iter().collect();
            positions.sort_unstable();
            positions
        }

        fn untied_by_template(written_type: &str) -> Vec<usize> {
            Self::untied(&format!("(def called (rust \"{{0}}\" {written_type}))"))
        }
    }

    #[test]
    fn a_written_lifetime_that_the_result_leaves_out_unties_its_argument() {
        let written = "(where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'b str)))";
        assert_eq!(UntiedFixture::untied_by_template(written), [0]);
    }

    #[test]
    fn an_inferred_signature_that_names_its_lifetime_unties_the_rest() {
        let source = "(defn called (x y) (->label :text x) (subs y 0 1))";
        assert_eq!(UntiedFixture::untied(source), [0]);
    }

    #[test]
    fn a_written_signature_of_a_function_unties_the_rest() {
        let source = "
            (type called (where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'b str))))
            (defn called (x y) y)";
        assert_eq!(UntiedFixture::untied(source), [0]);
    }

    #[test]
    fn a_result_with_an_elided_lifetime_ties_every_argument() {
        let written = "(fn ((ref str) int) (ref str))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_result_whose_type_hides_a_lifetime_ties_every_argument() {
        let written = "(where ('a) (fn ((ref 'a str)) label))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn an_iterator_result_ties_every_argument() {
        let written = "(where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (iterator (ref 'b str))))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_type_parameter_is_a_source() {
        let written = "(where (a b) (fn ((ref a) b) b))";
        assert_eq!(UntiedFixture::untied_by_template(written), [0]);
    }

    #[test]
    fn a_function_argument_may_link_two_type_parameters() {
        let written = "(where (a b) (fn (a (fn (a) b)) b))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_bound_that_names_another_type_may_link_the_two() {
        let written = "(where ((a (partial-eq b)) b) (fn ((ref a) b) b))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_trait_object_in_the_result_ties_every_argument() {
        let written = "(where ('a) (fn ((ref 'a str)) (box drawn)))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_place_that_hides_a_lifetime_may_store_another_argument() {
        let written = "(where ('a 'b) (fn ((mut label) (ref 'a str) (ref 'b str)) (ref 'b str)))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
        let without_a_result = "(where ('a) (fn ((mut label) (ref 'a str)) unit))";
        assert!(UntiedFixture::untied_by_template(without_a_result).is_empty());
    }

    #[test]
    fn a_partly_tied_argument_ties_every_argument() {
        let written = "(where ('a 'b 'c)
            (fn ((ref 'c str) (pair (ref 'a str) (ref 'b str))) (ref 'b str)))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn an_argument_that_another_argument_may_store_is_tied() {
        let written = "(where ('a 'b)
            (fn ((mut (vec (ref 'a str))) (ref 'a str) (ref 'b str)) (ref 'b str)))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_bare_type_parameter_is_carried_by_the_parts_that_mention_it() {
        let own = UntiedFixture::carrying("(where (a b) (fn (a b) (pair a b)))");
        assert_eq!(own, Some(vec![0]));
        let nested = UntiedFixture::carrying("(where (a b) (fn (a b) (pair b (vec a))))");
        assert_eq!(nested, Some(vec![1]));
    }

    #[test]
    fn a_parameter_that_may_link_to_another_part_is_carried_by_no_known_part() {
        for signature in [
            "(where (a b) (fn ((vec a) b) (pair (vec a) b)))",
            "(where ('a a b) (fn (a (ref 'a b)) (pair a (ref 'a b))))",
            "(where (a b) (fn (a (fn (a) b)) (pair a b)))",
            "(where (a b) (fn (a b) a))",
        ] {
            assert_eq!(UntiedFixture::carrying(signature), None, "{signature}");
        }
    }
}
