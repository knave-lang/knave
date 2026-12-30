use std::ops::BitOr;

use super::MentionedGenerics;
use super::lifetime_ties::LifetimeTies;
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
    outermost: TiedPositions,
    partial: TiedPositions,
}

impl TemplateTies {
    pub fn new(lifetime: &[usize], held: &[usize]) -> Self {
        Self {
            lifetime: TiedPositions::of(lifetime.iter().copied()),
            held: TiedPositions::of(held.iter().copied()),
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub fn beneath(self, positions: &[usize]) -> Self {
        Self {
            beneath: TiedPositions::of(positions.iter().copied()),
            ..self
        }
    }

    #[cfg(test)]
    pub fn in_part(self, positions: &[usize]) -> Self {
        Self {
            partial: TiedPositions::of(positions.iter().copied()),
            ..self
        }
    }

    pub fn of_method(
        scheme: &Scheme,
        pipelines: Pipelines,
        author: TemplateAuthor,
    ) -> Option<Self> {
        let names_each_lender = match &scheme.body {
            Type::Function(_, parameters, result) => {
                LifetimeTies::name_each_lender(parameters, result)
            }
            _ => true,
        };
        names_each_lender.then(|| Self::of(scheme, pipelines, author))
    }

    pub fn of(scheme: &Scheme, pipelines: Pipelines, author: TemplateAuthor) -> Self {
        let Type::Function(_, parameters, result) = &scheme.body else {
            return Self::default();
        };
        let generics: Vec<GenericId> = scheme.params.iter().map(|param| param.id).collect();
        let iterators = IteratorTies::new(pipelines, author);
        let lifetime = TiedPositions::of(LifetimeTies::lent_positions(parameters, result)).union(
            &TiedPositions::of(iterators.kept_references(parameters, result)),
        );
        let adapted = TiedPositions::of(iterators.adapted(parameters, result));
        let held =
            TiedPositions::of(Self::held_ties(parameters, result, &generics)).union(&adapted);
        let beneath = TiedPositions::of(
            Self::behind_references(&held, parameters)
                .filter(|position| !lifetime.contains(*position)),
        );
        let partial = TiedPositions::of(
            (held.positions())
                .filter(|position| !lifetime.contains(*position) && !adapted.contains(*position))
                .filter(|position| Self::is_held_in_part(&parameters[*position], result)),
        );
        Self {
            lifetime,
            held,
            beneath,
            outermost: TiedPositions::default(),
            partial,
        }
    }

    pub fn holding(parameters: &[Type], positions: Vec<usize>) -> Self {
        let held = TiedPositions::of(positions);
        Self {
            beneath: TiedPositions::of(Self::behind_references(&held, parameters)),
            held,
            ..Self::default()
        }
    }

    fn behind_references(held: &TiedPositions, parameters: &[Type]) -> impl Iterator<Item = usize> {
        held.positions()
            .filter(|position| parameters[*position].is_reference())
    }

    fn is_held_in_part(parameter: &Type, result: &Type) -> bool {
        !TypeLifetimes::of(parameter).all().is_empty()
            || parameter != result
                && (MentionedGenerics::of(parameter).ids().iter())
                    .any(|generic| !result.mentions(*generic))
    }

    pub fn keeping(&self, keeps: impl Fn(usize, PositionTie) -> bool) -> Self {
        let kept = |positions: &TiedPositions| {
            TiedPositions::of(positions.positions().filter(|position| {
                self.tie_at(*position)
                    .is_some_and(|tie| keeps(*position, tie))
            }))
        };
        Self {
            lifetime: kept(&self.lifetime),
            held: kept(&self.held),
            beneath: kept(&self.beneath),
            outermost: kept(&self.outermost),
            partial: kept(&self.partial),
        }
    }

    pub fn with_outermost(self, position: usize) -> Self {
        Self {
            outermost: self.outermost.union(&TiedPositions::of([position])),
            ..self
        }
    }

    pub fn tie_at(&self, position: usize) -> Option<PositionTie> {
        if self.lifetime.contains(position) {
            Some(PositionTie::Lent)
        } else if self.outermost.contains(position) {
            Some(PositionTie::LentOutermost)
        } else if self.beneath.contains(position) {
            Some(PositionTie::HeldBeneath)
        } else if self.held.contains(position) {
            Some(PositionTie::Held)
        } else {
            None
        }
    }

    pub fn may_tie_only_part_of(&self, position: usize) -> bool {
        self.partial.contains(position)
    }

    fn reads_beneath(&self, position: usize) -> bool {
        !self.held.contains(position) || self.beneath.contains(position)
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
}

impl BitOr for TemplateTies {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        let held = self.held.union(&other.held);
        let beneath =
            TiedPositions::of(held.positions().filter(|position| {
                self.reads_beneath(*position) && other.reads_beneath(*position)
            }));
        Self {
            lifetime: self.lifetime.union(&other.lifetime),
            held,
            beneath,
            outermost: self.outermost.union(&other.outermost),
            partial: self.partial.union(&other.partial),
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
    use crate::core::{BindingId, ClosureKind, ParameterMark, PrimitiveType};
    use crate::types::PositionTie;
    use crate::types::pipelines::Pipelines;
    use crate::types::rust_types::{RustType, RustTypeTable};
    use crate::types::template_author::TemplateAuthor;
    use crate::types::ty::{GenericId, GenericParam, Lifetime, Scheme, Type};

    struct TiesFixture;

    impl TiesFixture {
        const ITERATOR: BindingId = BindingId::from_index(4);

        fn iterator_of(item: Type) -> Type {
            Type::Named(Self::ITERATOR, vec![item])
        }

        fn rust_types() -> RustTypeTable {
            let mut iterator = RustType::spelled("impl Iterator<Item = {0}>");
            iterator.marks.add(0, ParameterMark::Yielded);
            let mut table = RustTypeTable::default();
            table.add(Self::ITERATOR, iterator);
            table
        }

        fn generic() -> Type {
            Type::Generic(GenericId::new(0))
        }

        fn written(inner: Type) -> Type {
            Type::Ref(Lifetime::written(BindingId::from_index(7)), Box::new(inner))
        }

        fn other_generic() -> Type {
            Type::Generic(GenericId::new(1))
        }

        fn ties(parameters: Vec<Type>, result: Type) -> TemplateTies {
            let scheme = Scheme {
                lifetimes: Vec::new(),
                params: vec![Self::param(0, "a"), Self::param(1, "b")],
                body: Type::Function(ClosureKind::Fn, parameters, Box::new(result)),
            };
            TemplateTies::of(
                &scheme,
                Pipelines::new(&Self::rust_types()),
                TemplateAuthor::Prelude,
            )
        }

        fn param(index: usize, name: &str) -> GenericParam {
            GenericParam {
                id: GenericId::new(index),
                name: Rc::from(name),
                bounds: Vec::new(),
            }
        }
    }

    #[test]
    fn an_elided_result_borrows_the_one_parameter_that_holds_a_reference() {
        let index = Type::Primitive(PrimitiveType::Usize);
        let at = TiesFixture::ties(
            vec![Type::shared(TiesFixture::generic()), index],
            Type::shared(TiesFixture::generic()),
        );
        assert_eq!(at, TemplateTies::new(&[0], &[0]));
    }

    #[test]
    fn an_elided_result_borrows_every_parameter_that_holds_a_reference() {
        let text = Type::str_ref();
        assert_eq!(
            TiesFixture::ties(vec![text.clone(), text.clone()], text),
            TemplateTies::new(&[0, 1], &[])
        );
    }

    #[test]
    fn a_written_lifetime_ties_every_parameter_that_carries_it() {
        let text = || TiesFixture::written(Type::Primitive(PrimitiveType::Str));
        let ties = TiesFixture::ties(vec![text(), text(), Type::str_ref()], text());
        assert_eq!(ties, TemplateTies::new(&[0, 1], &[]));
    }

    #[test]
    fn a_type_variable_ties_what_a_parameter_holds_and_not_its_loan() {
        let vector = Type::mutable(TiesFixture::generic());
        let pop = TiesFixture::ties(vec![vector], TiesFixture::generic());
        let either = TiesFixture::ties(
            vec![TiesFixture::generic(), TiesFixture::generic()],
            TiesFixture::generic(),
        );
        let held_beneath = TemplateTies::new(&[], &[0]).beneath(&[0]);
        assert_eq!(pop, held_beneath.in_part(&[0]));
        assert_eq!(either, TemplateTies::new(&[], &[0, 1]));
    }

    #[test]
    fn a_parameter_with_only_a_type_variable_the_result_lacks_holds_nothing_for_it() {
        let lookup = TiesFixture::ties(
            vec![TiesFixture::generic(), TiesFixture::other_generic()],
            TiesFixture::generic(),
        );
        assert_eq!(lookup, TemplateTies::new(&[], &[0]));
    }

    #[test]
    fn each_position_has_the_strongest_tie_its_parameter_carries() {
        let vector = Type::mutable(TiesFixture::generic());
        let index = Type::Primitive(PrimitiveType::Usize);
        let pop = TiesFixture::ties(vec![vector, index], TiesFixture::generic());
        let at = TiesFixture::ties(
            vec![Type::shared(TiesFixture::generic())],
            Type::shared(TiesFixture::generic()),
        );
        let either = TiesFixture::ties(vec![TiesFixture::generic()], TiesFixture::generic());
        assert_eq!(at.tie_at(0), Some(PositionTie::Lent));
        assert_eq!(pop.tie_at(0), Some(PositionTie::HeldBeneath));
        assert_eq!(either.tie_at(0), Some(PositionTie::Held));
        assert_eq!(pop.tie_at(1), None);
    }

    #[test]
    fn a_reference_past_the_sixty_fourth_parameter_is_held_beneath() {
        let mut parameters = vec![Type::Primitive(PrimitiveType::Usize); 64];
        parameters.push(Type::shared(TiesFixture::generic()));
        let element = TiesFixture::ties(parameters, TiesFixture::generic());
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
        assert_eq!(ties, TemplateTies::new(&[0], &[]));
    }

    #[test]
    fn a_template_seen_at_two_types_keeps_the_ties_of_both() {
        let lent = TemplateTies::new(&[0], &[]);
        let held = TemplateTies::new(&[], &[1]).in_part(&[1]);
        let both = TemplateTies::new(&[0], &[1]).in_part(&[1]);
        assert_eq!(lent | held, both);
    }

    #[test]
    fn a_widened_tie_reads_beneath_a_reference_only_when_every_type_does() {
        let behind = TemplateTies::new(&[], &[0]).beneath(&[0]);
        let plain = TemplateTies::new(&[], &[0]);
        let untied = TemplateTies::new(&[], &[]);
        assert_eq!(behind.clone() | plain.clone(), plain);
        assert_eq!(behind.clone() | untied, behind);
    }

    #[test]
    fn a_parameter_with_a_type_variable_the_result_lacks_is_held_in_part() {
        let pair = Type::Named(
            BindingId::from_index(3),
            vec![TiesFixture::generic(), TiesFixture::other_generic()],
        );
        let ties = TiesFixture::ties(vec![pair, TiesFixture::generic()], TiesFixture::generic());
        assert!(ties.may_tie_only_part_of(0));
        assert!(!ties.may_tie_only_part_of(1));
    }

    #[test]
    fn a_parameter_with_only_type_variables_of_the_result_is_held_whole() {
        let vector = Type::Named(BindingId::from_index(3), vec![TiesFixture::generic()]);
        let ties = TiesFixture::ties(vec![vector], TiesFixture::generic());
        assert_eq!(ties.tie_at(0), Some(PositionTie::Held));
        assert!(!ties.may_tie_only_part_of(0));
    }

    #[test]
    fn an_iterator_that_the_result_adapts_is_held_whole() {
        let source = TiesFixture::iterator_of(TiesFixture::generic());
        let adapted = TiesFixture::iterator_of(TiesFixture::other_generic());
        let ties = TiesFixture::ties(vec![source], adapted);
        assert_eq!(ties.tie_at(0), Some(PositionTie::Held));
        assert!(!ties.may_tie_only_part_of(0));
    }

    #[test]
    fn a_method_whose_type_is_no_function_ties_nothing() {
        let scheme = Scheme {
            lifetimes: Vec::new(),
            params: Vec::new(),
            body: TiesFixture::generic(),
        };
        let ties = TemplateTies::of_method(
            &scheme,
            Pipelines::new(&RustTypeTable::default()),
            TemplateAuthor::Prelude,
        );
        assert_eq!(ties, Some(TemplateTies::default()));
    }
}
