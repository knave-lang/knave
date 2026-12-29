use rustc_hash::{FxHashMap, FxHashSet};

use super::assemblies::Assemblies;
use super::assembly::Assembly;
use super::assembly_form::AssemblyForm;
use super::function_source::{FunctionSource, FunctionSources};
use crate::source::Span;
use crate::types::{GenericId, Type, TypeVar, TypedExpr};

struct ReachingFunction {
    source: FunctionSource,
    span: Span,
    field: usize,
}

impl ReachingFunction {
    fn is_checked_last(&self, built: &Assembly<'_>) -> bool {
        built.form != AssemblyForm::Literal
            && matches!(self.source, FunctionSource::Closure(_))
            && built.parts[self.field].1.span == self.span
    }
}

pub(super) struct FunctionPlaces<'a> {
    assemblies: Assemblies<'a>,
    sources: FunctionSources<'a>,
    reaching: Vec<Vec<ReachingFunction>>,
    with_unknown_function: FxHashSet<usize>,
    field: usize,
}

impl<'a> FunctionPlaces<'a> {
    pub(super) fn new(assemblies: Assemblies<'a>) -> Self {
        Self {
            assemblies,
            sources: FunctionSources::new(assemblies.plan()),
            reaching: Vec::new(),
            with_unknown_function: FxHashSet::default(),
            field: 0,
        }
    }

    pub(super) fn functions_to_cast(
        mut self,
        built: &Assembly<'_>,
        open: FxHashMap<GenericId, Type>,
    ) -> Vec<Span> {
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
        if !place.has_vars() {
            return;
        }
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
            return self.record(place, FunctionSource::ArrayOfSeveral, value.span);
        }
        let places = Assembly::bound(&assembly.result, place);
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
            Some(source) => self.record(place, source, value.span),
            None => {
                self.with_unknown_function.insert(place);
            }
        }
    }

    fn record(&mut self, place: usize, source: FunctionSource, span: Span) {
        let field = self.field;
        self.reaching[place].push(ReachingFunction {
            source,
            span,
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

    fn function_to_cast(reaching: &[ReachingFunction], built: &Assembly<'_>) -> Option<Span> {
        let (first, others) = reaching.split_first()?;
        let is_shared = others.iter().any(|other| other.source != first.source)
            && others.iter().any(|other| other.field != first.field);
        let first_checked = reaching
            .iter()
            .find(|function| !function.is_checked_last(built));
        let is_typed =
            first_checked.is_some_and(|function| function.source == FunctionSource::ArrayOfSeveral);
        (is_shared && !is_typed).then_some(first.span)
    }
}
