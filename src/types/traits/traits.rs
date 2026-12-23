use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::candidate_answer::CandidateAnswer;
use super::rust_trait::RustTrait;
use super::trait_inclusions::TraitInclusions;
use super::trait_rows_reach::LoweredRows;
use crate::core::BindingId;
use crate::types::obligations::Implementor;
use crate::types::obligations::IndexedImplementors;
use crate::types::obligations::{FittingRow, ImplementorMatch, PatternMatch, Selection};
use crate::types::projection::ProjectionTable;
use crate::types::ty::{Bound, GenericId, Scheme, Type};

#[derive(Default)]
pub struct TraitTable {
    traits: FxHashMap<BindingId, RustTrait>,
    projections: Rc<ProjectionTable>,
    normalized_implementors: FxHashMap<BindingId, IndexedImplementors>,
    inclusions: Rc<TraitInclusions>,
}

impl TraitTable {
    pub fn projections_mut(&mut self) -> &mut ProjectionTable {
        Rc::get_mut(&mut self.projections).expect("projections are shared only after collection")
    }

    pub fn share_projections(&mut self) -> Rc<ProjectionTable> {
        for (binding, rust_trait) in &self.traits {
            let Some(rows) = rust_trait.rows().get() else {
                continue;
            };
            let normalized: Vec<Implementor> = rows
                .implementors()
                .iter()
                .filter_map(|implementor| Self::normalized(&self.projections, implementor))
                .collect();
            if !normalized.is_empty() {
                let indexed = IndexedImplementors::new(normalized);
                self.normalized_implementors.insert(*binding, indexed);
            }
        }
        Rc::clone(&self.projections)
    }

    fn normalized(projections: &ProjectionTable, implementor: &Implementor) -> Option<Implementor> {
        let body = projections.normalize(&implementor.scheme.body)?;
        Some(Implementor {
            scheme: Scheme {
                body,
                ..implementor.scheme.clone()
            },
            argument: implementor.argument.clone(),
        })
    }

    pub fn projections(&self) -> &Rc<ProjectionTable> {
        &self.projections
    }

    pub fn add(&mut self, binding: BindingId, rust_trait: RustTrait) {
        self.traits.insert(binding, rust_trait);
    }

    pub fn include(&mut self, including: BindingId, included: BindingId) {
        Rc::make_mut(&mut self.inclusions).add(including, included);
    }

    pub fn inclusions(&self) -> &Rc<TraitInclusions> {
        &self.inclusions
    }

    pub fn rows(&self, binding: BindingId) -> TraitRows<'_> {
        TraitRows {
            rust_trait: self.traits.get(&binding),
            normalized: self.normalized_implementors.get(&binding),
            included: self.inclusions.included_traits(binding),
            table: self,
        }
    }

    fn own_rows<'s, 'a>(
        &'s self,
        binding: BindingId,
        target: &'a Type,
    ) -> impl Iterator<Item = &'s Implementor> + use<'s, 'a> {
        let reached = self
            .traits
            .get(&binding)
            .map(|rust_trait| rust_trait.rows().reached().implementors());
        let normalized = self.normalized_implementors.get(&binding);
        reached
            .into_iter()
            .chain(normalized)
            .flat_map(move |rows| rows.candidates(target))
    }

    pub fn satisfies(&self, bound: &Bound, candidate: &Type, answer: &dyn CandidateAnswer) -> bool {
        if let Some(answered) = answer.answer(candidate, bound) {
            return answered;
        }
        if let Type::Generic(_) = candidate {
            return false;
        }
        match self.rows(bound.binding).select(bound, candidate) {
            Selection::Implemented { requirements, .. } => requirements.iter().all(|requirement| {
                self.satisfies(&requirement.bound, &requirement.implementor, answer)
            }),
            Selection::Undecided => answer.accepts_an_undecided_row(),
            Selection::Missing => false,
        }
    }

    pub fn implies(&self, declared: &Bound, required: &Bound, implementor: GenericId) -> bool {
        self.brings(declared, &|brought| brought.meets(required, implementor))
    }

    pub fn brings(&self, declared: &Bound, wanted: &dyn Fn(&Bound) -> bool) -> bool {
        self.brings_unvisited(declared, wanted, &mut FxHashSet::default())
    }

    fn brings_unvisited(
        &self,
        declared: &Bound,
        wanted: &dyn Fn(&Bound) -> bool,
        visited: &mut FxHashSet<BindingId>,
    ) -> bool {
        if wanted(declared) {
            return true;
        }
        let in_including = |binding| Bound {
            binding,
            ..declared.clone()
        };
        let including = self.inclusions.including_traits(declared.binding);
        if including
            .iter()
            .any(|binding| wanted(&in_including(*binding)))
        {
            return true;
        }
        visited.insert(declared.binding)
            && self.get(declared.binding).is_some_and(|rust_trait| {
                rust_trait
                    .rows()
                    .reached()
                    .supertraits()
                    .iter()
                    .any(|supertrait| self.brings_unvisited(supertrait, wanted, visited))
            })
    }

    pub fn implemented_exactly_by(&self, types: &[Type]) -> Option<BindingId> {
        let mut matching = self
            .traits
            .iter()
            .filter_map(|(binding, rust_trait)| Some((binding, rust_trait.rows().get()?)))
            .filter(|(_, rows)| Self::implementors_are(rows, types))
            .map(|(binding, _)| *binding);
        let found = matching.next()?;
        matching.next().is_none().then_some(found)
    }

    fn implementors_are(rows: &LoweredRows, types: &[Type]) -> bool {
        rows.implementors().iter().len() == types.len()
            && types.iter().all(|ty| {
                rows.implementors()
                    .iter()
                    .any(|implementor| implementor.scheme.body == *ty)
            })
    }

    pub fn with_paths(&self, paths: &[&str]) -> Vec<BindingId> {
        let mut found: Vec<BindingId> = self
            .traits
            .iter()
            .filter(|(_, rust_trait)| paths.contains(&rust_trait.path.as_ref()))
            .map(|(binding, _)| *binding)
            .collect();
        found.sort();
        found
    }

    pub fn reached_rows_mut(&mut self, binding: BindingId) -> Option<&mut LoweredRows> {
        let rust_trait = self.traits.get_mut(&binding)?;
        Some(rust_trait.rows_mut().reached_mut())
    }

    pub fn get(&self, binding: BindingId) -> Option<&RustTrait> {
        self.traits.get(&binding)
    }
}

pub struct TraitRows<'t> {
    rust_trait: Option<&'t RustTrait>,
    normalized: Option<&'t IndexedImplementors>,
    included: &'t [BindingId],
    table: &'t TraitTable,
}

impl<'t> TraitRows<'t> {
    pub fn select(&self, bound: &Bound, target: &Type) -> Selection {
        let Some(rust_trait) = self.rust_trait else {
            return Selection::Missing;
        };
        let normalized = self.normalized(target);
        let associated = rust_trait.associated.is_some();
        let select =
            |row: &Implementor| ImplementorMatch::select(row, bound, &normalized, associated);
        let own = Self::own_rows(rust_trait, self.normalized, &normalized)
            .map(select)
            .fold(Selection::Missing, Selection::best);
        self.included_rows(&normalized)
            .map(select)
            .fold(own, Selection::best)
    }

    pub fn settle_lone_row(&self, bound: &Bound, target: &Type) -> Option<Selection> {
        let normalized = self.normalized(target);
        let mut fitting = self.fitting(bound, &normalized);
        let only = fitting.next()?;
        if fitting.next().is_some() {
            return None;
        }
        ImplementorMatch::settle(only.implementor, bound, &normalized)
    }

    pub fn fitting_rows(&self, bound: &Bound, target: &Type) -> Vec<FittingRow<'t>> {
        let normalized = self.normalized(target);
        self.fitting(bound, &normalized).collect()
    }

    pub fn required_traits(&self) -> impl Iterator<Item = BindingId> {
        let rows = self
            .rust_trait
            .and_then(|rust_trait| rust_trait.rows().get());
        rows.into_iter()
            .flat_map(|rows| rows.implementors().iter())
            .flat_map(|row| &row.scheme.params)
            .flat_map(|param| &param.bounds)
            .map(|bound| bound.binding)
    }

    pub fn fits_subject(&self, target: &Type) -> bool {
        let normalized = self.normalized(target);
        self.candidate_rows(&normalized).any(|row| {
            let fit = ImplementorMatch::match_pattern(row, &row.scheme.body, &normalized);
            !matches!(fit, PatternMatch::Missing)
        })
    }

    fn fitting<'a>(
        &'a self,
        bound: &'a Bound,
        normalized: &'a Type,
    ) -> impl Iterator<Item = FittingRow<'t>> + 'a {
        self.candidate_rows(normalized)
            .filter_map(move |row| FittingRow::of(row, bound, normalized))
    }

    fn normalized(&self, target: &Type) -> Type {
        self.table.projections.normalize_deep(target)
    }

    pub fn candidate_rows<'a>(
        &'a self,
        target: &'a Type,
    ) -> impl Iterator<Item = &'t Implementor> + 'a {
        (self.rust_trait.into_iter()).flat_map(move |rust_trait| self.rows(rust_trait, target))
    }

    fn rows<'a>(
        &'a self,
        rust_trait: &'t RustTrait,
        target: &'a Type,
    ) -> impl Iterator<Item = &'t Implementor> + 'a {
        Self::own_rows(rust_trait, self.normalized, target).chain(self.included_rows(target))
    }

    fn own_rows<'a>(
        rust_trait: &'t RustTrait,
        normalized: Option<&'t IndexedImplementors>,
        target: &'a Type,
    ) -> impl Iterator<Item = &'t Implementor> + use<'t, 'a> {
        Some(rust_trait.rows().reached().implementors())
            .into_iter()
            .chain(normalized)
            .flat_map(move |rows| rows.candidates(target))
    }

    fn included_rows<'a>(&'a self, target: &'a Type) -> impl Iterator<Item = &'t Implementor> + 'a {
        let table = self.table;
        self.included
            .iter()
            .flat_map(move |included| table.own_rows(*included, target))
    }
}

#[cfg(test)]
mod tests {
    use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind, ModuleId, PrimitiveType};
    use crate::types::obligations::Selection;
    use crate::types::traits::trait_arguments::TraitArguments;
    use crate::types::{
        Bound, GenericId, GenericParam, Implementor, LoweredRows, RustTrait, Scheme, TraitTable,
        Type, TypeVar,
    };

    struct TraitsFixture {
        bindings: BindingArena,
        traits: TraitTable,
    }

    impl TraitsFixture {
        fn new() -> Self {
            Self {
                bindings: BindingArena::default(),
                traits: TraitTable::default(),
            }
        }

        fn add(&mut self, name: &str, implementors: &[PrimitiveType]) -> BindingId {
            let binding = self.bindings.add(BindingInfo::new(
                name.into(),
                BindingKind::Trait(ModuleId::new(0)),
                None,
            ));
            self.traits.add(
                binding,
                RustTrait::written(
                    std::rc::Rc::from(name),
                    None,
                    LoweredRows::new(
                        implementors
                            .iter()
                            .map(|primitive| Implementor {
                                scheme: Scheme::monomorphic(Type::Primitive(*primitive)),
                                argument: None,
                            })
                            .collect(),
                        Vec::new(),
                    ),
                ),
            );
            binding
        }

        fn add_seconds(&mut self, name: &str, seconds: &[PrimitiveType]) -> BindingId {
            let binding = self.add(name, &[]);
            self.traits.add(
                binding,
                RustTrait::written(
                    std::rc::Rc::from(name),
                    None,
                    LoweredRows::new(
                        seconds
                            .iter()
                            .map(|second| Implementor {
                                scheme: Scheme::monomorphic(Type::Primitive(PrimitiveType::I64)),
                                argument: Some(Type::Primitive(*second)),
                            })
                            .collect(),
                        Vec::new(),
                    ),
                ),
            );
            binding
        }

        fn settles_an_open_second(&self, binding: BindingId) -> Option<Type> {
            let bound = Bound::with_argument(binding, Type::Var(TypeVar::new(0)));
            match self
                .traits
                .rows(binding)
                .settle_lone_row(&bound, &Type::Primitive(PrimitiveType::I64))
            {
                Some(Selection::Implemented { argument, .. }) => argument,
                _ => None,
            }
        }

        fn add_blanket(&mut self, name: &str) -> BindingId {
            let binding = self.add(name, &[]);
            let every = GenericId::new(0);
            let blanket = Implementor {
                scheme: Scheme {
                    lifetimes: Vec::new(),
                    params: vec![GenericParam {
                        id: every,
                        name: "T".into(),
                        bounds: Vec::new(),
                    }],
                    body: Type::Generic(every),
                },
                argument: None,
            };
            self.traits.add(
                binding,
                RustTrait::written(
                    std::rc::Rc::from(name),
                    None,
                    LoweredRows::new(vec![blanket], Vec::new()),
                ),
            );
            binding
        }

        fn require(&mut self, binding: BindingId, required: BindingId) {
            self.traits.add(
                binding,
                RustTrait::written(
                    std::rc::Rc::from("Cycled"),
                    None,
                    LoweredRows::new(Vec::new(), vec![Bound::plain(required)]),
                ),
            );
        }
    }

    #[test]
    fn a_lone_row_settles_an_open_second_type() {
        let mut fixture = TraitsFixture::new();
        let holds = fixture.add_seconds("Holds", &[PrimitiveType::U8]);
        assert_eq!(
            fixture.settles_an_open_second(holds),
            Some(Type::Primitive(PrimitiveType::U8))
        );
    }

    #[test]
    fn two_rows_leave_an_open_second_type_open() {
        let mut fixture = TraitsFixture::new();
        let holds = fixture.add_seconds("Holds", &[PrimitiveType::U8, PrimitiveType::I64]);
        assert_eq!(fixture.settles_an_open_second(holds), None);
    }

    #[test]
    fn rows_select_the_row_of_a_closed_second_type() {
        let mut fixture = TraitsFixture::new();
        let holds = fixture.add_seconds("Holds", &[PrimitiveType::U8, PrimitiveType::I64]);
        let implementor = Type::Primitive(PrimitiveType::I64);
        let wanted = Bound::with_argument(holds, Type::Primitive(PrimitiveType::U8));
        let unwanted = Bound::with_argument(holds, Type::Primitive(PrimitiveType::Bool));
        let rows = fixture.traits.rows(holds);
        assert!(matches!(
            rows.select(&wanted, &implementor),
            Selection::Implemented { .. }
        ));
        assert!(matches!(
            rows.select(&unwanted, &implementor),
            Selection::Missing
        ));
    }

    #[test]
    fn a_trait_with_a_row_of_no_second_type_links_its_argument() {
        let mut fixture = TraitsFixture::new();
        let comparable = fixture.add("Comparable", &[PrimitiveType::I64]);
        let holds = fixture.add_seconds("Holds", &[PrimitiveType::U8]);
        let arguments = TraitArguments::of(&fixture.traits);
        assert!(arguments.links(comparable));
        assert!(!arguments.links(holds));
    }

    #[test]
    fn a_walk_through_a_requirement_cycle_ends() {
        let mut fixture = TraitsFixture::new();
        let first = fixture.add("First", &[]);
        let second = fixture.add("Second", &[]);
        let unrelated = fixture.add("Third", &[]);
        fixture.require(first, second);
        fixture.require(second, first);
        let start = Bound::plain(first);
        assert!(
            fixture
                .traits
                .brings(&start, &|brought| brought.binding == second)
        );
        assert!(
            !fixture
                .traits
                .brings(&start, &|brought| brought.binding == unrelated)
        );
    }

    #[test]
    fn the_trait_implemented_by_exactly_the_types_is_found() {
        let mut fixture = TraitsFixture::new();
        let numbers = [PrimitiveType::I64, PrimitiveType::U8];
        fixture.add(
            "printable",
            &[PrimitiveType::I64, PrimitiveType::U8, PrimitiveType::Bool],
        );
        fixture.add("textual", &[PrimitiveType::Char, PrimitiveType::Bool]);
        let integer = fixture.add("integer", &numbers);
        let types = numbers.map(Type::Primitive);
        assert_eq!(fixture.traits.implemented_exactly_by(&types), Some(integer));
    }

    #[test]
    fn two_traits_implemented_by_exactly_the_types_find_none() {
        let mut fixture = TraitsFixture::new();
        let numbers = [PrimitiveType::I64, PrimitiveType::U8];
        fixture.add("integer", &numbers);
        fixture.add("countable", &numbers);
        let types = numbers.map(Type::Primitive);
        assert_eq!(fixture.traits.implemented_exactly_by(&types), None);
    }

    #[test]
    fn a_bound_with_a_second_type_implies_itself_and_not_another_second_type() {
        let mut fixture = TraitsFixture::new();
        let compared = fixture.add("PartialEq", &[]);
        let implementor = GenericId::new(0);
        let with_string = Bound::with_argument(compared, Type::Primitive(PrimitiveType::String));
        let with_str = Bound::with_argument(compared, Type::Primitive(PrimitiveType::Str));
        assert!(
            fixture
                .traits
                .implies(&with_string, &with_string, implementor)
        );
        assert!(!fixture.traits.implies(&with_string, &with_str, implementor));
    }

    #[test]
    fn the_answer_for_a_candidate_overrides_the_rows() {
        let mut fixture = TraitsFixture::new();
        let printable = fixture.add("printable", &[PrimitiveType::I64]);
        let number = Type::Primitive(PrimitiveType::I64);
        let refuse = |_: &Type, _: &Bound| Some(false);
        let defer = |_: &Type, _: &Bound| None;
        let bound = Bound::plain(printable);
        assert!(!fixture.traits.satisfies(&bound, &number, &refuse));
        assert!(fixture.traits.satisfies(&bound, &number, &defer));
    }

    #[test]
    fn a_generic_without_an_answer_satisfies_no_bound() {
        let mut fixture = TraitsFixture::new();
        let anything = fixture.add_blanket("anything");
        let generic = Type::Generic(GenericId::new(1));
        let bound = Bound::plain(anything);
        let defer = |_: &Type, _: &Bound| None;
        let accept = |_: &Type, _: &Bound| Some(true);
        assert!(!fixture.traits.satisfies(&bound, &generic, &defer));
        assert!(fixture.traits.satisfies(&bound, &generic, &accept));
    }
}
