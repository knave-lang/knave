use std::rc::Rc;

use super::enclosing_definition::EnclosingDefinition;
use super::finalizer_sources::FinalizerSources;
use super::finalizer_state::FinalizerState;
use super::inferred_text::InferredText;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::declarations::GenericDeclarations;
use crate::types::schemes::Generalization;
use crate::types::ty::{Bound, GenericParam, Scheme, Type, TypeVar};
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::unification::TypeVariables;

pub(in crate::types) struct TypeTextWriter<'w, 'c> {
    state: &'w mut FinalizerState<'c>,
    sources: FinalizerSources<'c>,
    enclosing: &'w EnclosingDefinition,
}

impl<'w, 'c> TypeTextWriter<'w, 'c> {
    pub(in crate::types) fn new(
        state: &'w mut FinalizerState<'c>,
        sources: FinalizerSources<'c>,
        enclosing: &'w EnclosingDefinition,
    ) -> Self {
        Self {
            state,
            sources,
            enclosing,
        }
    }

    pub(in crate::types) fn write(&mut self, operand: &TypedExpr) -> Rc<str> {
        let scheme = self.generalize(&operand.ty, operand.span);
        let text: Rc<str> = self
            .sources
            .display(self.state.generics)
            .outside_messages()
            .scheme(&scheme)
            .into();
        self.state.records.type_texts.record(
            self.enclosing.binding(),
            InferredText::new(Rc::clone(&text), scheme, Self::named_definition(operand)),
        );
        text
    }

    fn named_definition(operand: &TypedExpr) -> Option<BindingId> {
        match operand.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => Some(binding),
            _ => None,
        }
    }

    fn generalize(&mut self, operand: &Type, span: Span) -> Scheme {
        let open: Vec<OpenVariable> = self
            .open_vars(operand, span)
            .into_iter()
            .map(|var| self.open_variable(var))
            .collect();
        let mut names = self.enclosing.free_names();
        let params: Vec<GenericParam> = open
            .into_iter()
            .map(|variable| {
                let name = names.next().expect("parameter names never run out");
                self.generalize_variable(variable, &name)
            })
            .collect();
        Scheme {
            lifetimes: Vec::new(),
            params: params
                .into_iter()
                .map(|param| self.with_named_bounds(param))
                .collect(),
            body: self.state.unifier.resolve(operand),
        }
    }

    fn open_vars(&mut self, operand: &Type, span: Span) -> Vec<TypeVar> {
        let mut open_vars = Vec::new();
        for var in self.vars_with_their_bounds(operand) {
            match self.state.unifier.literal_kind(var) {
                Some(literal) => Generalization::new(self.state.unifier, self.state.generics, span)
                    .default_literal(var, literal),
                None => open_vars.push(var),
            }
        }
        open_vars
    }

    fn vars_with_their_bounds(&self, operand: &Type) -> Vec<TypeVar> {
        let mut vars = self.type_variables().free_in(operand);
        let mut position = 0;
        while let Some(var) = vars.get(position).copied() {
            for named in self.vars_in_bounds(var) {
                if !vars.contains(&named) {
                    vars.push(named);
                }
            }
            position += 1;
        }
        vars
    }

    fn vars_in_bounds(&self, var: TypeVar) -> Vec<TypeVar> {
        self.self_plain_bounds(var)
            .iter()
            .filter_map(|bound| bound.argument.as_ref())
            .flat_map(|argument| self.type_variables().free_in(argument))
            .collect()
    }

    fn self_plain_bounds(&self, var: TypeVar) -> Vec<Bound> {
        let bounds = self.type_variables().self_plain_bounds(var);
        self.sources.generic_bounds(bounds)
    }

    fn type_variables(&self) -> TypeVariables<'_> {
        TypeVariables::new(self.state.unifier)
    }

    fn open_variable(&self, var: TypeVar) -> OpenVariable {
        OpenVariable {
            var,
            bounds: self.self_plain_bounds(var),
        }
    }

    fn generalize_variable(&mut self, variable: OpenVariable, name: &str) -> GenericParam {
        GenericDeclarations::new(self.state.generics, self.state.unifier).generalize(
            variable.var,
            name,
            variable.bounds,
        )
    }

    fn with_named_bounds(&self, mut param: GenericParam) -> GenericParam {
        for bound in &mut param.bounds {
            bound.argument = bound
                .argument
                .as_ref()
                .map(|argument| self.state.unifier.resolve(argument));
        }
        param
    }
}

struct OpenVariable {
    var: TypeVar,
    bounds: Vec<Bound>,
}
