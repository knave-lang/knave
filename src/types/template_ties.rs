use std::borrow::Borrow;
use std::collections::BTreeSet;

use super::pipelines::Pipelines;
use super::position_tie::PositionTie;
use super::template_author::TemplateAuthor;
use super::tied_positions::TiedPositions;
use super::ty::{GenericId, Lifetime, Scheme, Type};
use super::type_lifetimes::TypeLifetimes;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TemplateTies {
    lifetime: TiedPositions,
    held: TiedPositions,
    beneath: TiedPositions,
    through_callbacks: TiedPositions,
}

impl TemplateTies {
    pub fn new(lifetime: &[usize], held: &[usize]) -> Self {
        Self {
            lifetime: TiedPositions::of(lifetime.iter().copied()),
            held: TiedPositions::of(held.iter().copied()),
            beneath: TiedPositions::default(),
            through_callbacks: TiedPositions::default(),
        }
    }

    pub fn beneath(self, positions: &[usize]) -> Self {
        Self {
            beneath: TiedPositions::of(positions.iter().copied()),
            ..self
        }
    }

    pub fn of(scheme: &Scheme, pipelines: Pipelines, author: TemplateAuthor) -> Option<Self> {
        let Type::Function(_, parameters, result) = &scheme.body else {
            return Some(Self::default());
        };
        let generics: Vec<GenericId> = scheme.params.iter().map(|param| param.id).collect();
        let iterators = IteratorTies::new(pipelines, author);
        let lifetime = TiedPositions::of(Self::lifetime_ties(parameters, result)?).union(
            &TiedPositions::of(iterators.kept_references(parameters, result)),
        );
        let shared = TiedPositions::of(Self::held_ties(parameters, result, &generics));
        let adapted = TiedPositions::of(iterators.adapted(parameters, result));
        let held = shared.union(&adapted);
        let through_callbacks =
            TiedPositions::of(adapted.positions().filter(|position| {
                !shared.contains(*position) && Self::take_a_callback(parameters)
            }));
        let beneath = TiedPositions::of(held.positions().filter(|position| {
            !lifetime.contains(*position)
                && matches!(parameters[*position], Type::Ref(..) | Type::Mut(..))
        }));
        Some(Self {
            lifetime,
            held,
            beneath,
            through_callbacks,
        })
    }

    fn take_a_callback(parameters: &[Type]) -> bool {
        parameters
            .iter()
            .any(|parameter| matches!(parameter, Type::Function(..)))
    }

    pub fn widened(known: Option<Self>, other: Option<Self>) -> Option<Self> {
        let (known, other) = (known?, other?);
        let held = known.held.union(&other.held);
        let beneath =
            TiedPositions::of(held.positions().filter(|position| {
                known.reads_beneath(*position) && other.reads_beneath(*position)
            }));
        let through_callbacks = TiedPositions::of(held.positions().filter(|position| {
            known.holds_only_through_callbacks(*position)
                && other.holds_only_through_callbacks(*position)
        }));
        Some(Self {
            lifetime: known.lifetime.union(&other.lifetime),
            held,
            beneath,
            through_callbacks,
        })
    }

    pub fn tie_at(&self, position: usize) -> Option<PositionTie> {
        if self.lifetime.contains(position) {
            Some(PositionTie::Lent)
        } else if self.beneath.contains(position) {
            Some(PositionTie::HeldBeneath)
        } else if self.through_callbacks.contains(position) {
            Some(PositionTie::HeldThroughCallbacks)
        } else if self.held.contains(position) {
            Some(PositionTie::Held)
        } else {
            None
        }
    }

    fn reads_beneath(&self, position: usize) -> bool {
        !self.held.contains(position) || self.beneath.contains(position)
    }

    fn holds_only_through_callbacks(&self, position: usize) -> bool {
        !self.held.contains(position) || self.through_callbacks.contains(position)
    }

    fn held_ties(parameters: &[Type], result: &Type, generics: &[GenericId]) -> Vec<usize> {
        let shared: Vec<GenericId> = generics
            .iter()
            .copied()
            .filter(|generic| result.mentions(*generic))
            .collect();
        parameters
            .iter()
            .enumerate()
            .filter(|(_, parameter)| shared.iter().any(|generic| parameter.mentions(*generic)))
            .map(|(position, _)| position)
            .collect()
    }

    pub fn lent_positions<P: Borrow<Type>>(parameters: &[P], result: &Type) -> Option<Vec<usize>> {
        Self::lifetime_ties(parameters, result)
    }

    fn lifetime_ties<P: Borrow<Type>>(parameters: &[P], result: &Type) -> Option<Vec<usize>> {
        let mut tied = BTreeSet::new();
        for output in TypeLifetimes::of(result).all() {
            tied.extend(Self::sources_of(output, parameters)?);
        }
        Some(tied.into_iter().collect())
    }

    fn sources_of<P: Borrow<Type>>(output: Lifetime, parameters: &[P]) -> Option<Vec<usize>> {
        let inputs: Vec<(usize, Lifetime)> = parameters
            .iter()
            .enumerate()
            .flat_map(|(position, parameter)| {
                TypeLifetimes::of(parameter.borrow())
                    .all()
                    .into_iter()
                    .map(move |lifetime| (position, lifetime))
            })
            .collect();
        match output {
            Lifetime::Written(_) => Some(
                inputs
                    .iter()
                    .filter(|(_, input)| *input == output)
                    .map(|(position, _)| *position)
                    .collect(),
            ),
            Lifetime::Elided => match inputs.as_slice() {
                [(position, _)] => Some(vec![*position]),
                _ => None,
            },
        }
    }
}

struct IteratorTies<'p> {
    pipelines: Pipelines<'p>,
    author: TemplateAuthor,
}

impl<'p> IteratorTies<'p> {
    fn new(pipelines: Pipelines<'p>, author: TemplateAuthor) -> Self {
        Self { pipelines, author }
    }

    fn adapted(&self, parameters: &[Type], result: &Type) -> Vec<usize> {
        let pipelines = self.pipelines;
        if !pipelines.holds_an_iterator(result) {
            return Vec::new();
        }
        let sources = parameters
            .iter()
            .enumerate()
            .filter(|(_, parameter)| pipelines.holds_an_iterator(parameter))
            .map(|(position, _)| position)
            .collect();
        self.keep_if_decided(sources, parameters)
    }

    fn kept_references(&self, parameters: &[Type], result: &Type) -> Vec<usize> {
        let pipelines = self.pipelines;
        if !pipelines.holds_an_iterator(result) {
            return Vec::new();
        }
        let sourced = parameters
            .iter()
            .any(|parameter| pipelines.holds_an_iterator(parameter));
        let sources = parameters
            .iter()
            .enumerate()
            .filter(|(_, parameter)| match parameter {
                Type::Ref(Lifetime::Elided, _) | Type::Generic(_) => !sourced,
                Type::Mut(Lifetime::Elided, referent) => {
                    !sourced || pipelines.holds_an_iterator(referent)
                }
                _ => false,
            })
            .map(|(position, _)| position)
            .collect();
        self.keep_if_decided(sources, parameters)
    }

    fn keep_if_decided(&self, sources: Vec<usize>, parameters: &[Type]) -> Vec<usize> {
        if self.author.knows_what_an_iterator_captures() {
            return sources;
        }
        match sources[..] {
            [only] if !matches!(parameters[only], Type::Generic(_)) => sources,
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::TemplateTies;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::types::PositionTie;
    use crate::types::pipelines::Pipelines;
    use crate::types::rust_types::RustTypeTable;
    use crate::types::template_author::TemplateAuthor;
    use crate::types::tied_positions::TiedPositions;
    use crate::types::ty::{GenericId, GenericParam, Lifetime, Scheme, Type};

    struct TiesFixture;

    impl TiesFixture {
        fn generic() -> Type {
            Type::Generic(GenericId::new(0))
        }

        fn written(inner: Type) -> Type {
            Type::Ref(Lifetime::written(BindingId::from_index(7)), Box::new(inner))
        }

        fn other_generic() -> Type {
            Type::Generic(GenericId::new(1))
        }

        fn param(index: usize, name: &str) -> GenericParam {
            GenericParam {
                id: GenericId::new(index),
                name: Rc::from(name),
                bounds: Vec::new(),
            }
        }

        fn ties(parameters: Vec<Type>, result: Type) -> Option<TemplateTies> {
            let scheme = Scheme {
                lifetimes: Vec::new(),
                params: vec![Self::param(0, "a"), Self::param(1, "b")],
                body: Type::Function(ClosureKind::Fn, parameters, Box::new(result)),
            };
            TemplateTies::of(
                &scheme,
                Pipelines::new(&RustTypeTable::default()),
                TemplateAuthor::Prelude,
            )
        }
    }

    #[test]
    fn an_elided_result_borrows_the_one_parameter_that_holds_a_reference() {
        let index = Type::Primitive(PrimitiveType::Usize);
        let at = TiesFixture::ties(
            vec![Type::shared(TiesFixture::generic()), index],
            Type::shared(TiesFixture::generic()),
        );
        assert_eq!(at, Some(TemplateTies::new(&[0], &[0])));
    }

    #[test]
    fn an_elided_result_with_two_borrowed_parameters_is_not_settled() {
        let text = Type::str_ref();
        assert_eq!(
            TiesFixture::ties(vec![text.clone(), text.clone()], text),
            None
        );
    }

    #[test]
    fn a_written_lifetime_ties_every_parameter_that_carries_it() {
        let text = || TiesFixture::written(Type::Primitive(PrimitiveType::Str));
        let ties = TiesFixture::ties(vec![text(), text(), Type::str_ref()], text());
        assert_eq!(ties, Some(TemplateTies::new(&[0, 1], &[])));
    }

    #[test]
    fn a_type_variable_ties_what_a_parameter_holds_and_not_its_loan() {
        let vector = Type::mutable(TiesFixture::generic());
        let pop = TiesFixture::ties(vec![vector], TiesFixture::generic());
        let either = TiesFixture::ties(
            vec![TiesFixture::generic(), TiesFixture::generic()],
            TiesFixture::generic(),
        );
        assert_eq!(pop, Some(TemplateTies::new(&[], &[0]).beneath(&[0])));
        assert_eq!(either, Some(TemplateTies::new(&[], &[0, 1])));
    }

    #[test]
    fn a_parameter_with_only_a_type_variable_the_result_lacks_holds_nothing_for_it() {
        let lookup = TiesFixture::ties(
            vec![TiesFixture::generic(), TiesFixture::other_generic()],
            TiesFixture::generic(),
        );
        assert_eq!(lookup, Some(TemplateTies::new(&[], &[0])));
    }

    #[test]
    fn each_position_has_the_strongest_tie_its_parameter_carries() {
        let vector = Type::mutable(TiesFixture::generic());
        let index = Type::Primitive(PrimitiveType::Usize);
        let pop = TiesFixture::ties(vec![vector, index], TiesFixture::generic())
            .expect("a type variable ties the result");
        let at = TiesFixture::ties(
            vec![Type::shared(TiesFixture::generic())],
            Type::shared(TiesFixture::generic()),
        )
        .expect("an elided result borrows its one reference");
        let either = TiesFixture::ties(vec![TiesFixture::generic()], TiesFixture::generic())
            .expect("a type variable ties the result");
        assert_eq!(at.tie_at(0), Some(PositionTie::Lent));
        assert_eq!(pop.tie_at(0), Some(PositionTie::HeldBeneath));
        assert_eq!(either.tie_at(0), Some(PositionTie::Held));
        assert_eq!(pop.tie_at(1), None);
    }

    #[test]
    fn a_reference_past_the_sixty_fourth_parameter_is_held_beneath() {
        let mut parameters = vec![Type::Primitive(PrimitiveType::Usize); 64];
        parameters.push(Type::shared(TiesFixture::generic()));
        let element = TiesFixture::ties(parameters, TiesFixture::generic())
            .expect("a type variable ties the result");
        assert_eq!(element.tie_at(64), Some(PositionTie::HeldBeneath));
    }

    #[test]
    fn a_function_parameter_brings_no_input_lifetime() {
        let callback = Type::Function(
            ClosureKind::Fn,
            vec![Type::str_ref()],
            Box::new(Type::bool()),
        );
        let ties = TiesFixture::ties(vec![Type::str_ref(), callback], Type::str_ref());
        assert_eq!(ties, Some(TemplateTies::new(&[0], &[])));
    }

    #[test]
    fn a_widened_tie_reads_through_callbacks_only_when_every_type_does() {
        let mapped = TemplateTies {
            through_callbacks: TiedPositions::of([0]),
            ..TemplateTies::new(&[], &[0])
        };
        let plain = TemplateTies::new(&[], &[0]);
        let untied = TemplateTies::new(&[], &[]);
        assert_eq!(mapped.tie_at(0), Some(PositionTie::HeldThroughCallbacks));
        assert_eq!(
            TemplateTies::widened(Some(mapped.clone()), Some(plain.clone())),
            Some(plain)
        );
        assert_eq!(
            TemplateTies::widened(Some(mapped.clone()), Some(untied)),
            Some(mapped)
        );
    }

    #[test]
    fn a_template_seen_at_two_types_keeps_the_ties_of_both() {
        let lent = Some(TemplateTies::new(&[0], &[]));
        let held = Some(TemplateTies::new(&[], &[0]));
        assert_eq!(
            TemplateTies::widened(lent, held),
            Some(TemplateTies::new(&[0], &[0]))
        );
    }

    #[test]
    fn a_template_unsettled_at_one_type_is_unsettled() {
        let lent = Some(TemplateTies::new(&[0], &[]));
        assert_eq!(TemplateTies::widened(lent, None), None);
    }

    #[test]
    fn a_widened_tie_reads_beneath_a_reference_only_when_every_type_does() {
        let behind = Some(TemplateTies::new(&[], &[0]).beneath(&[0]));
        let plain = Some(TemplateTies::new(&[], &[0]));
        let untied = Some(TemplateTies::new(&[], &[]));
        assert_eq!(
            TemplateTies::widened(behind.clone(), plain),
            Some(TemplateTies::new(&[], &[0]))
        );
        assert_eq!(
            TemplateTies::widened(behind, untied),
            Some(TemplateTies::new(&[], &[0]).beneath(&[0]))
        );
    }
}
