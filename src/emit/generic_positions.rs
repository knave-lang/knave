use super::type_anchor::{Certainty, TypeAnchor};
use super::untyped::LiteralContext;
use crate::core::{BindingId, TypeExpr, TypeExprKind};
use crate::types::{GenericParam, Type};

type Generics = Vec<usize>;

pub(super) struct GenericPositions {
    parameters: Vec<Generics>,
    result: Generics,
    bare: Vec<Option<usize>>,
}

pub(super) trait GivenArguments {
    fn count(&self) -> usize;
    fn read_a_context(&self, position: usize) -> bool;
    fn certainty(&self, position: usize) -> Certainty;
    fn is_typed(&self, position: usize) -> bool;
}

impl GenericPositions {
    pub(super) fn of_function(generics: &[GenericParam], function: &Type) -> Option<Self> {
        let Type::Function(_, parameters, result) = function else {
            return None;
        };
        let mentioned = |ty: &Type| Self::indexes(generics, |generic| ty.mentions(generic.id));
        let bounds = (generics.iter())
            .map(|generic| (generic.bounds.iter()).filter_map(|bound| bound.argument.as_ref()));
        let bare = parameters.iter().map(|ty| Self::bare_in(generics, ty));
        Some(Self {
            bare: bare.collect(),
            ..Self::linked((parameters, result), bounds, mentioned)
        })
    }

    pub(super) fn of_fields<'t>(
        generics: &[GenericParam],
        fields: impl Iterator<Item = &'t Type>,
    ) -> Self {
        let (parameters, bare) = fields
            .map(|ty| {
                let mentioned = Self::indexes(generics, |generic| ty.mentions(generic.id));
                (mentioned, Self::bare_in(generics, ty))
            })
            .unzip();
        Self {
            parameters,
            result: (0..generics.len()).collect(),
            bare,
        }
    }

    fn bare_in(generics: &[GenericParam], ty: &Type) -> Option<usize> {
        match ty {
            Type::Generic(id) => generics.iter().position(|generic| generic.id == *id),
            _ => None,
        }
    }

    pub(super) fn of_template(type_expr: &TypeExpr) -> Option<Self> {
        let binders = match type_expr.kind() {
            TypeExprKind::Where(binders, _) => binders.as_slice(),
            _ if type_expr.leaves_a_type_out() => &[],
            _ => return None,
        };
        let TypeExprKind::Function(_, written, result) = type_expr.where_body().kind() else {
            return None;
        };
        let mentioned = |type_expr: &TypeExpr| {
            Self::indexes(binders, |binder| {
                Self::names_variable(type_expr, binder.variable)
            })
        };
        let bounds = (binders.iter())
            .map(|binder| (binder.bounds.iter()).filter_map(|bound| bound.argument.as_ref()));
        let bare = (written.iter()).map(|written| match written.kind() {
            TypeExprKind::Named(variable, arguments) if arguments.is_empty() => binders
                .iter()
                .position(|binder| binder.variable == *variable),
            _ => None,
        });
        let positions = Self {
            bare: bare.collect(),
            ..Self::linked((written, result), bounds, mentioned)
        };
        Some(positions.with_types_left_out(binders.len(), (written, result)))
    }

    fn with_types_left_out(
        mut self,
        generics_written: usize,
        (written, result): (&[TypeExpr], &TypeExpr),
    ) -> Self {
        let types = self.parameters.iter_mut().chain([&mut self.result]);
        for (position, (generics, written)) in types.zip(written.iter().chain([result])).enumerate()
        {
            if written.leaves_a_type_out() {
                generics.push(generics_written + position);
            }
        }
        self
    }

    fn indexes<T>(generics: &[T], mentions: impl Fn(&T) -> bool) -> Generics {
        generics
            .iter()
            .enumerate()
            .filter(|(_, generic)| mentions(generic))
            .map(|(index, _)| index)
            .collect()
    }

    fn names_variable(type_expr: &TypeExpr, variable: BindingId) -> bool {
        matches!(type_expr.kind(), TypeExprKind::Named(binding, _) if *binding == variable)
            || type_expr
                .parts()
                .into_iter()
                .any(|part| Self::names_variable(part, variable))
    }

    fn linked<'t, T: 't, B: Iterator<Item = &'t T>>(
        (parameters, result): (&[T], &T),
        bounds: impl Iterator<Item = B>,
        mentioned: impl Fn(&T) -> Generics,
    ) -> Self {
        let links: Vec<Generics> = bounds
            .map(|arguments| arguments.flat_map(&mentioned).collect())
            .collect();
        let links_some = links.iter().any(|linked| !linked.is_empty());
        let with_links = |ty: &T| -> Generics {
            let named = mentioned(ty);
            if !links_some {
                return named;
            }
            (named.into_iter())
                .flat_map(|generic| Self::linked_to(generic, &links))
                .collect()
        };
        Self {
            parameters: parameters.iter().map(with_links).collect(),
            result: with_links(result),
            bare: Vec::new(),
        }
    }

    fn linked_to(generic: usize, links: &[Generics]) -> Generics {
        let linking = (0..links.len()).filter(|other| links[*other].contains(&generic));
        std::iter::once(generic)
            .chain(links[generic].iter().copied())
            .chain(linking)
            .collect()
    }

    pub(super) fn contexts(
        &self,
        arguments: &impl GivenArguments,
        outer: LiteralContext,
    ) -> Vec<LiteralContext> {
        (0..arguments.count())
            .map(|position| {
                if arguments.read_a_context(position) {
                    self.context(position, arguments, outer)
                } else {
                    LiteralContext::Known
                }
            })
            .collect()
    }

    fn context(
        &self,
        position: usize,
        arguments: &impl GivenArguments,
        outer: LiteralContext,
    ) -> LiteralContext {
        (self.parameters.get(position).into_iter().flatten())
            .map(|generic| match self.by_the_result(*generic, outer) {
                LiteralContext::Known => LiteralContext::Known,
                by_the_result => {
                    by_the_result.min(self.by_another_argument(*generic, position, arguments))
                }
            })
            .max()
            .unwrap_or(LiteralContext::Known)
    }

    fn by_the_result(&self, generic: usize, outer: LiteralContext) -> LiteralContext {
        if self.result.contains(&generic) {
            outer
        } else {
            LiteralContext::Unknown
        }
    }

    fn by_another_argument(
        &self,
        generic: usize,
        position: usize,
        arguments: &impl GivenArguments,
    ) -> LiteralContext {
        let is_the_anchor = self.anchor(generic, arguments) == Some(position);
        let is_a_literal = arguments.certainty(position) == Certainty::Literal;
        if is_the_anchor && !is_a_literal {
            LiteralContext::Unknown
        } else if self.is_beside_a_value_of_the_type(generic, position, arguments) {
            LiteralContext::Known
        } else if is_the_anchor && !self.is_beside_a_typed_value(generic, position, arguments) {
            LiteralContext::Unknown
        } else {
            LiteralContext::Presumed
        }
    }

    fn is_beside_a_typed_value(
        &self,
        generic: usize,
        position: usize,
        arguments: &impl GivenArguments,
    ) -> bool {
        (self.holding(generic, arguments))
            .any(|other| other != position && arguments.is_typed(other))
    }

    fn is_beside_a_value_of_the_type(
        &self,
        generic: usize,
        position: usize,
        arguments: &impl GivenArguments,
    ) -> bool {
        (self.bare.iter().take(arguments.count()).enumerate()).any(|(other, bare)| {
            other != position && *bare == Some(generic) && arguments.is_typed(other)
        })
    }

    fn anchor(&self, generic: usize, arguments: &impl GivenArguments) -> Option<usize> {
        TypeAnchor::among(
            self.holding(generic, arguments)
                .map(|position| (position, arguments.certainty(position))),
        )
    }

    fn holding(
        &self,
        generic: usize,
        arguments: &impl GivenArguments,
    ) -> impl Iterator<Item = usize> + '_ {
        let given = self.parameters.len().min(arguments.count());
        (0..given).filter(move |position| self.parameters[*position].contains(&generic))
    }
}
