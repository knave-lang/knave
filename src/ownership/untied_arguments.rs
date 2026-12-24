use rustc_hash::FxHashSet;

use super::signature_ties::SignatureTies;
use super::tied_parts::TiedParts;
use crate::types::owners::HeldBorrows;
use crate::types::{
    GenericParam, Lifetime, Pipelines, Scheme, Type, TypeLifetimes, TypedDefinition, TypedProgram,
};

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
        if self.captures_every_lifetime(definition) {
            return FxHashSet::default();
        }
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

    pub fn scheme_that_names_each_part<'d>(
        &self,
        definition: &'d TypedDefinition,
    ) -> Option<&'d Scheme> {
        let is_function = definition.value.lambda_value().is_some();
        (!is_function || !self.captures_every_lifetime(definition)).then_some(&definition.scheme)
    }

    fn captures_every_lifetime(&self, function: &TypedDefinition) -> bool {
        matches!(&function.scheme.body, Type::Function(_, _, result)
            if self.pipelines.may_hold_a_closure(result))
    }

    pub fn named_parts<'s>(&self, scheme: &'s Scheme) -> Option<&'s [Type]> {
        let Type::Function(_, parameters, result) = &scheme.body else {
            return None;
        };
        let Type::Named(_, parts) = result.as_ref() else {
            return None;
        };
        let names_each_borrow = self.program.borrow_lifetimes(result) == 0
            && !Self::hides_a_borrow(result)
            && !self.may_link_two_borrows(scheme, parameters);
        names_each_borrow.then_some(parts.as_slice())
    }

    pub fn may_share_a_borrow(&self, part: &Type, origin: &Type) -> bool {
        TiedParts::of(part).shares_a_source_with(origin)
            || self.share_an_unnamed_lifetime(part, origin)
            || self.may_capture(part, origin)
    }

    fn share_an_unnamed_lifetime(&self, part: &Type, origin: &Type) -> bool {
        let is_unnamed = |ty: &Type| self.hides_a_lifetime(ty);
        let holds_one = |ty: &Type| is_unnamed(ty) || TypeLifetimes::of(ty).names_written();
        is_unnamed(part) && holds_one(origin) || is_unnamed(origin) && holds_one(part)
    }

    fn may_capture(&self, iterating: &Type, parameter: &Type) -> bool {
        self.pipelines.holds_an_iterator(iterating) && !self.names_every_borrow(parameter)
    }

    fn names_every_borrow(&self, parameter: &Type) -> bool {
        let is_written_borrow =
            matches!(parameter, Type::Ref(lifetime, _) if *lifetime != Lifetime::Elided);
        is_written_borrow
            || !self.hides_a_lifetime(parameter)
                && !self.pipelines.may_hold_a_closure(parameter)
                && !Self::contains(parameter, &|part| matches!(part, Type::Generic(_)))
    }

    fn apart_from_the_result(&self, scheme: &Scheme) -> FxHashSet<usize> {
        let Type::Function(_, parameters, result) = &scheme.body else {
            return FxHashSet::default();
        };
        if Self::hides_a_borrow(result)
            || Self::ties_a_part(parameters, result)
            || self.may_link_two_borrows(scheme, parameters)
        {
            return FxHashSet::default();
        }
        (0..parameters.len())
            .filter(|position| Self::is_apart(*position, parameters, result))
            .filter(|position| !self.may_capture(result, &parameters[*position]))
            .collect()
    }

    fn hides_a_borrow(result: &Type) -> bool {
        Self::contains(result, &|part| {
            matches!(part, Type::Function(..) | Type::TraitObject(_))
        })
    }

    fn may_link_two_borrows(&self, scheme: &Scheme, parameters: &[Type]) -> bool {
        Self::hides_a_link(scheme, parameters)
            || (parameters.iter()).any(|parameter| self.may_store_an_unnamed_borrow(parameter))
    }

    fn hides_a_link(scheme: &Scheme, parameters: &[Type]) -> bool {
        let is_function = |part: &Type| matches!(part, Type::Function(..));
        (scheme.params.iter()).any(Self::names_another_type)
            || (parameters.iter()).any(|parameter| Self::contains(parameter, &is_function))
    }

    fn may_store_an_unnamed_borrow(&self, parameter: &Type) -> bool {
        let held = HeldBorrows::new(self.program);
        Self::contains(parameter, &|part| match part {
            Type::Ref(_, place) => self.hides_a_lifetime(place) && held.may_change_inside(place),
            Type::Mut(_, place) => self.hides_a_lifetime(place),
            _ => false,
        })
    }

    fn hides_a_lifetime(&self, ty: &Type) -> bool {
        self.program.borrow_lifetimes(ty) > 0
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
                 (deftype (cell item) (rust \"std::cell::RefCell<{{0}}>\"))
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
            Self::carrying_of(&source)
        }

        fn carrying_of(source: &str) -> Option<Vec<usize>> {
            let fixture = Self::new(source);
            let untied = UntiedArguments::new(fixture.typed.program());
            let scheme = untied.scheme_that_names_each_part(fixture.definition("called"))?;
            let parts = untied.named_parts(scheme)?.iter().enumerate();
            let origin = &scheme.body.parameters().expect("a function")[0];
            let carrying = parts.filter(|(_, part)| untied.may_share_a_borrow(part, origin));
            Some(carrying.map(|(position, _)| position).collect())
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
    fn an_iterator_result_unties_an_argument_whose_written_lifetime_it_leaves_out() {
        let written = "(where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (iterator (ref 'b str))))";
        assert_eq!(UntiedFixture::untied_by_template(written), [0]);
    }

    #[test]
    fn an_iterator_result_ties_an_argument_whose_borrow_has_no_name() {
        for written in [
            "(where ('b) (fn ((ref str) (ref 'b str)) (iterator (ref 'b str))))",
            "(where (a 'b) (fn (a (ref 'b str)) (iterator (ref 'b str))))",
            "(where ('b) (fn ((iterator (ref 'b str)) (ref 'b str)) (iterator int)))",
        ] {
            assert!(
                UntiedFixture::untied_by_template(written).is_empty(),
                "{written}"
            );
        }
    }

    #[test]
    fn a_function_whose_result_is_an_iterator_captures_every_argument() {
        let source = "
            (type called (where ('a 'b)
              (fn ((ref 'a (vec int)) (ref 'b (vec int))) (iterator (ref 'b int)))))
            (defn called (x y) (iter y))";
        assert!(UntiedFixture::untied(source).is_empty());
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
    fn a_shared_borrow_of_a_plain_struct_stores_no_other_argument() {
        let written = "(where ('a 'b) (fn ((ref 'a label) (ref 'b str)) (ref 'b str)))";
        assert_eq!(UntiedFixture::untied_by_template(written), [0]);
        let iterating =
            "(where ('a 'b) (fn ((ref 'a label) (ref 'b str)) (iterator (ref 'b str))))";
        assert_eq!(UntiedFixture::untied_by_template(iterating), [0]);
    }

    #[test]
    fn an_iterator_may_capture_an_iterator_argument() {
        let written = "(where ('b) (fn ((iterator int) (ref 'b str)) (iterator (ref 'b str))))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
    }

    #[test]
    fn a_shared_borrow_of_an_unknown_rust_type_may_store_another_argument() {
        let written =
            "(where ('a 'b) (fn ((ref (cell label)) (ref 'a str) (ref 'b str)) (ref 'b str)))";
        assert!(UntiedFixture::untied_by_template(written).is_empty());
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
    fn a_part_of_the_result_carries_the_argument_whose_borrow_it_names() {
        for (signature, carrying) in [
            ("(where (a b) (fn (a b) (pair a b)))", vec![0]),
            ("(where (a b) (fn (a b) (pair b (vec a))))", vec![1]),
            ("(where (a b) (fn ((vec a) b) (pair (vec a) b)))", vec![0]),
            (
                "(where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (pair (ref 'a str) (ref 'b str))))",
                vec![0],
            ),
            (
                "(where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (pair (iterator (ref 'b str)) (ref 'a str))))",
                vec![1],
            ),
            (
                "(where ('b) (fn ((ref str) (ref 'b str)) (pair (iterator (ref 'b str)) int)))",
                vec![0],
            ),
        ] {
            assert_eq!(
                UntiedFixture::carrying(signature),
                Some(carrying),
                "{signature}"
            );
        }
    }

    #[test]
    fn a_result_that_hides_a_borrow_names_no_part() {
        for signature in [
            "(where (a b) (fn (a (fn (a) b)) (pair a b)))",
            "(where (a b) (fn (a b) a))",
            "(fn ((ref str) int) (pair (ref str) int))",
            "(where (a b) (fn (a b) (pair (box drawn) b)))",
            "(where (a b) (fn (a b (mut label)) (pair a b)))",
        ] {
            assert_eq!(UntiedFixture::carrying(signature), None, "{signature}");
        }
        assert_eq!(UntiedFixture::carrying_of("(def called 1)"), None);
    }

    #[test]
    fn a_function_with_an_iterator_in_its_result_names_no_part() {
        let source = "
            (type called (where ('a 'b)
              (fn ((ref 'a (vec int)) (ref 'b (vec int))) (pair (iterator (ref 'b int)) int))))
            (defn called (x y) (pair (iter y) 1))";
        assert_eq!(UntiedFixture::carrying_of(source), None);
    }
}
