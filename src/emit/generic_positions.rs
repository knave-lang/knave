use super::type_anchor::{Certainty, TypeAnchor};
use super::untyped::{LiteralContext, NumberTraits};
use crate::core::{BindingId, RustTemplate, TypeExpr, TypeExprKind};
use crate::types::{GenericParam, Type};

type Generics = Vec<usize>;

pub(super) struct GenericPositions {
    parameters: Vec<Generics>,
    result: Generics,
    links: PositionLinks,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PositionLinks {
    Absent,
    EqualNumbers,
    Unequal,
}

pub(super) trait GivenArguments {
    fn count(&self) -> usize;
    fn read_a_context(&self, position: usize) -> bool;
    fn certainty(&self, position: usize) -> Certainty;
    fn beside(&self, position: usize) -> LiteralContext;
    fn are_one_number(&self) -> bool;
}

impl GenericPositions {
    pub(super) fn of_function(
        generics: &[GenericParam],
        function: &Type,
        traits: &NumberTraits,
    ) -> Option<Self> {
        let Type::Function(_, parameters, result) = function else {
            return None;
        };
        let mentioned = |ty: &Type| Self::indexes(generics, |generic| ty.mentions(generic.id));
        let links: Vec<Generics> = generics
            .iter()
            .map(|generic| {
                generic
                    .bounds
                    .iter()
                    .filter_map(|bound| bound.argument.as_ref())
                    .flat_map(mentioned)
                    .collect()
            })
            .collect();
        let parameters = parameters.iter().map(mentioned).collect();
        let linking = generics
            .iter()
            .flat_map(|linked| &linked.bounds)
            .filter(|bound| bound.argument.is_some())
            .map(|bound| bound.binding);
        let positions = Self::linked(parameters, mentioned(result), &links);
        Some(positions.linked_by(linking, traits))
    }

    pub(super) fn of_fields<'t>(
        generics: &[GenericParam],
        fields: impl Iterator<Item = &'t Type>,
    ) -> Self {
        Self {
            parameters: fields
                .map(|ty| Self::indexes(generics, |generic| ty.mentions(generic.id)))
                .collect(),
            result: (0..generics.len()).collect(),
            links: PositionLinks::Absent,
        }
    }

    pub(super) fn of_template(type_expr: &TypeExpr, traits: &NumberTraits) -> Option<Self> {
        let binders = match type_expr.kind() {
            TypeExprKind::Where(binders, _) => binders.as_slice(),
            _ if RustTemplate::has_a_type_left_out_of(type_expr) => &[],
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
        let links: Vec<Generics> = binders
            .iter()
            .map(|binder| {
                binder
                    .bounds
                    .iter()
                    .filter_map(|bound| bound.argument.as_ref())
                    .flat_map(mentioned)
                    .collect()
            })
            .collect();
        let parameters = written.iter().map(mentioned).collect();
        let linking = binders
            .iter()
            .flat_map(|linked| &linked.bounds)
            .filter(|bound| bound.argument.is_some())
            .map(|bound| bound.binding);
        let positions = Self::linked(parameters, mentioned(result), &links);
        let positions = positions.linked_by(linking, traits);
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
            if RustTemplate::has_a_type_left_out_of(written) {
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

    fn linked(parameters: Vec<Generics>, result: Generics, links: &[Generics]) -> Self {
        if links.iter().all(Generics::is_empty) {
            return Self {
                parameters,
                result,
                links: PositionLinks::Absent,
            };
        }
        let with_links = |generics: &Generics| -> Generics {
            generics
                .iter()
                .flat_map(|generic| Self::linked_to(*generic, links))
                .collect()
        };
        Self {
            parameters: parameters.iter().map(with_links).collect(),
            result: with_links(&result),
            links: PositionLinks::Unequal,
        }
    }

    fn linked_by(self, linking: impl Iterator<Item = BindingId>, traits: &NumberTraits) -> Self {
        let equal = self.links == PositionLinks::Unequal && traits.pair_equal_numbers(linking);
        Self {
            links: if equal {
                PositionLinks::EqualNumbers
            } else {
                self.links
            },
            ..self
        }
    }

    fn linked_to(generic: usize, links: &[Generics]) -> Generics {
        let linking = (0..links.len()).filter(|other| links[*other].contains(&generic));
        std::iter::once(generic)
            .chain(links[generic].iter().copied())
            .chain(linking)
            .collect()
    }

    pub(super) fn fix_the_result(&self, arguments: &impl GivenArguments) -> bool {
        (self.result.iter())
            .all(|generic| self.beside(*generic, arguments) == LiteralContext::Known)
    }

    fn beside(&self, generic: usize, arguments: &impl GivenArguments) -> LiteralContext {
        let is_settled_alone = match self.links {
            PositionLinks::Absent => true,
            PositionLinks::EqualNumbers => arguments.are_one_number(),
            PositionLinks::Unequal => false,
        };
        if !is_settled_alone {
            return LiteralContext::Presumed;
        }
        self.holding(generic, arguments)
            .map(|position| arguments.beside(position))
            .find(|context| *context == LiteralContext::Known)
            .unwrap_or(LiteralContext::Presumed)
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
        if arguments.certainty(position) == Certainty::Literal {
            return self.beside_a_literal(generic, position, arguments);
        }
        if self.anchor(generic, arguments) == Some(position) {
            LiteralContext::Unknown
        } else {
            self.beside(generic, arguments)
        }
    }

    fn beside_a_literal(
        &self,
        generic: usize,
        position: usize,
        arguments: &impl GivenArguments,
    ) -> LiteralContext {
        match self.beside(generic, arguments) {
            LiteralContext::Known => LiteralContext::Known,
            _ if self.anchor(generic, arguments) == Some(position) => LiteralContext::Unknown,
            beside => beside,
        }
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
