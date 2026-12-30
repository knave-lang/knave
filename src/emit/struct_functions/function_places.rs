use rustc_hash::{FxHashMap, FxHashSet};

use super::assemblies::Assemblies;
use super::assembly::Assembly;
use super::assembly_form::AssemblyForm;
use super::field_source::{FieldSource, FieldSources};
use crate::types::{GenericId, SchemeBindings, Type, TypeVar, TypedExpr};

struct ReachingFunction {
    source: FieldSource,
    function: *const TypedExpr,
    field: usize,
}

impl ReachingFunction {
    fn is_checked_last(&self, built: &Assembly<'_>) -> bool {
        built.form != AssemblyForm::Literal
            && matches!(self.source, FieldSource::Closure(_))
            && std::ptr::eq(built.parts[self.field].1, self.function)
    }
}

pub(super) struct FunctionPlaces<'a> {
    assemblies: Assemblies<'a>,
    sources: FieldSources<'a>,
    reaching: Vec<Vec<ReachingFunction>>,
    with_unknown_function: FxHashSet<usize>,
    field: usize,
}

impl<'a> FunctionPlaces<'a> {
    pub(super) fn new(assemblies: Assemblies<'a>) -> Self {
        Self {
            assemblies,
            sources: FieldSources::new(assemblies.plan()),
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
        if let Some(place) = self.place_of_several_functions(place, assembly) {
            return self.record(place, FieldSource::ArrayOfSeveral, value);
        }
        let places = SchemeBindings::generics_bound_by(&assembly.result, place);
        for (declared, part) in &assembly.parts {
            self.fill(&declared.substitute(&places), part);
        }
    }

    fn place_of_several_functions(&self, place: &Type, assembly: &Assembly<'_>) -> Option<usize> {
        let (Type::Named(_, parts), AssemblyForm::TemplateCall) = (place, assembly.form) else {
            return None;
        };
        let [Type::Var(element)] = parts.as_slice() else {
            return None;
        };
        let mut sources =
            (assembly.parts.iter()).filter_map(|(_, part)| self.sources.written_at(part));
        let first = sources.next()?;
        sources
            .any(|source| source != first)
            .then(|| element.index())
    }

    fn reach(&mut self, place: usize, value: &TypedExpr) {
        match self.sources.written_at(value) {
            Some(source) => self.record(place, source, value),
            None => {
                self.with_unknown_function.insert(place);
            }
        }
    }

    fn record(&mut self, place: usize, source: FieldSource, function: &TypedExpr) {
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
            first_checked.is_some_and(|function| function.source == FieldSource::ArrayOfSeveral);
        (is_shared && !is_typed).then_some(first.function)
    }
}
