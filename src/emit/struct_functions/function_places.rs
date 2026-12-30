use rustc_hash::{FxHashMap, FxHashSet};

use super::assemblies::Assemblies;
use super::assembly::Assembly;
use super::assembly_form::AssemblyForm;
use super::field_source::FieldSource;
use super::field_sources::FieldSources;
use crate::emit::called_templates::CalledTemplates;
use crate::emit::written_values::HolderTemplate;
use crate::types::{GenericId, PassedCall, SchemeBindings, Type, TypeVar, TypedExpr};

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlaceSource {
    One(FieldSource),
    ArrayOfSeveral,
}

struct ReachingFunction {
    source: PlaceSource,
    function: *const TypedExpr,
    field: usize,
}

impl ReachingFunction {
    fn is_checked_last(&self, built: &Assembly<'_>) -> bool {
        built.form != AssemblyForm::Literal
            && matches!(self.source, PlaceSource::One(source) if source.is_closure())
            && std::ptr::eq(built.parts[self.field].1, self.function)
    }
}

pub(super) struct FunctionPlaces<'a> {
    assemblies: Assemblies<'a>,
    sources: FieldSources<'a>,
    templates: CalledTemplates<'a>,
    reaching: Vec<Vec<ReachingFunction>>,
    with_unknown_function: FxHashSet<usize>,
    field: usize,
}

impl<'a> FunctionPlaces<'a> {
    pub(super) fn new(assemblies: Assemblies<'a>) -> Self {
        Self {
            assemblies,
            sources: FieldSources::new(assemblies.plan()),
            templates: CalledTemplates::new(assemblies.program(), assemblies.plan()),
            reaching: Vec::new(),
            with_unknown_function: FxHashSet::default(),
            field: 0,
        }
    }

    pub(super) fn functions_to_cast(
        mut self,
        built: &Assembly<'_>,
        open: FxHashMap<GenericId, Type>,
    ) -> Vec<*const TypedExpr> {
        let places = (open.into_iter())
            .map(|(generic, ty)| (generic, self.with_places(&ty)))
            .collect();
        for (field, (declared, value)) in built.parts.iter().enumerate() {
            self.field = field;
            self.fill(&declared.substitute(&places), value);
        }
        (0..self.reaching.len())
            .filter(|place| !self.with_unknown_function.contains(place))
            .filter_map(|place| Self::function_to_cast(&self.reaching[place], built))
            .collect()
    }

    fn with_places(&mut self, ty: &Type) -> Type {
        match ty {
            Type::Function(..) => {
                self.reaching.push(Vec::new());
                Type::Var(TypeVar::new(self.reaching.len() - 1))
            }
            _ => ty.map_parts(|part| self.with_places(part)),
        }
    }

    fn fill(&mut self, place: &Type, value: &TypedExpr) {
        match (place, self.assemblies.of(value)) {
            (Type::Var(place), _) => self.reach(place.index(), value),
            (_, Some(assembly)) => self.fill_parts(place, value, &assembly),
            (_, None) => self.reach_with_unknown_function(place),
        }
    }

    fn fill_parts(&mut self, place: &Type, value: &TypedExpr, assembly: &Assembly<'_>) {
        if assembly.result.holds_function() {
            return self.reach_with_unknown_function(place);
        }
        if let Some(place) = Self::element_of(place)
            && self.is_array_of_several_functions(value, assembly)
        {
            return self.record(place, PlaceSource::ArrayOfSeveral, value);
        }
        let places = SchemeBindings::generics_bound_by(&assembly.result, place);
        for (declared, part) in &assembly.parts {
            self.fill(&declared.substitute(&places), part);
        }
    }

    fn element_of(place: &Type) -> Option<usize> {
        match place {
            Type::Named(_, parts) => match parts.as_slice() {
                [Type::Var(element)] => Some(element.index()),
                _ => None,
            },
            _ => None,
        }
    }

    fn is_array_of_several_functions(&self, value: &TypedExpr, assembly: &Assembly<'_>) -> bool {
        let mut sources =
            (assembly.parts.iter()).filter_map(|(_, part)| self.sources.written_at(part));
        let first = sources.next();
        sources.any(|source| Some(source) != first) && self.is_array(value)
    }

    fn is_array(&self, value: &TypedExpr) -> bool {
        let template = PassedCall::of(value).and_then(|call| self.templates.of(call.callee));
        template.is_some_and(|template| {
            matches!(
                HolderTemplate::of(&template.template),
                Some(HolderTemplate::Vector)
            )
        })
    }

    fn reach(&mut self, place: usize, value: &TypedExpr) {
        match self.sources.written_at(value) {
            Some(source) => self.record(place, PlaceSource::One(source), value),
            None => {
                self.with_unknown_function.insert(place);
            }
        }
    }

    fn record(&mut self, place: usize, source: PlaceSource, function: &TypedExpr) {
        let field = self.field;
        self.reaching[place].push(ReachingFunction {
            source,
            function,
            field,
        });
    }

    fn reach_with_unknown_function(&mut self, place: &Type) {
        match place {
            Type::Var(place) => {
                self.with_unknown_function.insert(place.index());
            }
            _ => {
                (place.parts().into_iter()).for_each(|part| self.reach_with_unknown_function(part))
            }
        }
    }

    fn function_to_cast(
        reaching: &[ReachingFunction],
        built: &Assembly<'_>,
    ) -> Option<*const TypedExpr> {
        let (first, others) = reaching.split_first()?;
        let is_shared = others.iter().any(|other| other.source != first.source)
            && others.iter().any(|other| other.field != first.field);
        let first_checked = reaching
            .iter()
            .find(|function| !function.is_checked_last(built));
        let is_typed =
            first_checked.is_some_and(|function| function.source == PlaceSource::ArrayOfSeveral);
        (is_shared && !is_typed).then_some(first.function)
    }
}
