use super::signature_slot::SignatureSlot;
use super::type_anchor::{Certainty, TypeAnchor};
use super::type_context::TypeContext;
use crate::core::{BindingId, RustTemplate, TypeExpr, TypeExprKind};
use crate::types::{GenericParam, Type};

type Generics = Vec<usize>;

pub(super) struct GenericPositions {
    parameters: Vec<Generics>,
    result: Generics,
    whole_parameters: Vec<Option<usize>>,
    whole_result: Option<usize>,
}

impl GenericPositions {
    const PLACE: usize = 0;
    const STORED_TYPE: usize = 0;

    pub(super) fn of_function(generics: &[GenericParam], function: &Type) -> Option<Self> {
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
        let whole = |ty: &Type| {
            generics
                .iter()
                .position(|each| *ty.referent() == Type::Generic(each.id))
        };
        Some(Self {
            whole_parameters: parameters.iter().map(whole).collect(),
            whole_result: whole(result),
            ..Self::linked(
                parameters.iter().map(mentioned).collect(),
                mentioned(result),
                &links,
            )
        })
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
            whole_parameters: Vec::new(),
            whole_result: None,
        }
    }

    pub(super) fn of_branches(count: usize) -> Self {
        Self {
            parameters: vec![vec![0]; count],
            result: vec![0],
            whole_parameters: vec![Some(0); count],
            whole_result: Some(0),
        }
    }

    pub(super) fn of_template(template: &RustTemplate, function: &Type) -> Option<Self> {
        if template.has_written_type() {
            Self::of_written_type(&template.type_expr)
        } else {
            (function.parameters()).map(|parameters| Self::of_store(parameters.len()))
        }
    }

    fn of_written_type(type_expr: &TypeExpr) -> Option<Self> {
        let TypeExprKind::Where(binders, body) = type_expr.kind() else {
            return None;
        };
        let TypeExprKind::Function(_, parameters, result) = body.kind() else {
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
        let whole = |type_expr: &TypeExpr| {
            (binders.iter())
                .position(|binder| Self::is_or_lends_the_variable(type_expr, binder.variable))
        };
        Some(Self {
            whole_parameters: parameters.iter().map(whole).collect(),
            whole_result: whole(result),
            ..Self::linked(
                parameters.iter().map(mentioned).collect(),
                mentioned(result),
                &links,
            )
        })
    }

    fn of_store(count: usize) -> Self {
        let item = count.saturating_sub(1);
        let holds_the_stored_type = |position| position == Self::PLACE || position == item;
        let parameters = (0..count)
            .map(|position| {
                (holds_the_stored_type(position)
                    .then_some(Self::STORED_TYPE)
                    .into_iter())
                .collect()
            })
            .collect();
        Self::of_parts(parameters, Vec::new())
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
        Self::is_the_variable(type_expr, variable)
            || type_expr
                .parts()
                .into_iter()
                .any(|part| Self::names_variable(part, variable))
    }

    fn is_or_lends_the_variable(type_expr: &TypeExpr, variable: BindingId) -> bool {
        match type_expr.kind() {
            TypeExprKind::Reference(_, _, lent) => Self::is_or_lends_the_variable(lent, variable),
            _ => Self::is_the_variable(type_expr, variable),
        }
    }

    fn is_the_variable(type_expr: &TypeExpr, variable: BindingId) -> bool {
        matches!(type_expr.kind(), TypeExprKind::Named(binding, _) if *binding == variable)
    }

    fn linked(parameters: Vec<Generics>, result: Generics, links: &[Generics]) -> Self {
        if links.iter().all(Generics::is_empty) {
            return Self::of_parts(parameters, result);
        }
        let with_links = |generics: &Generics| -> Generics {
            generics
                .iter()
                .flat_map(|generic| Self::linked_to(*generic, links))
                .collect()
        };
        Self::of_parts(
            parameters.iter().map(with_links).collect(),
            with_links(&result),
        )
    }

    fn of_parts(parameters: Vec<Generics>, result: Generics) -> Self {
        Self {
            parameters,
            result,
            whole_parameters: Vec::new(),
            whole_result: None,
        }
    }

    fn linked_to(generic: usize, links: &[Generics]) -> Generics {
        let linking = (0..links.len()).filter(|other| links[*other].contains(&generic));
        std::iter::once(generic)
            .chain(links[generic].iter().copied())
            .chain(linking)
            .collect()
    }

    pub(super) fn at(&self, slot: SignatureSlot) -> &[usize] {
        match slot {
            SignatureSlot::Parameter(position) => {
                self.parameters.get(position).map_or(&[], Vec::as_slice)
            }
            SignatureSlot::Result => &self.result,
        }
    }

    pub(super) fn whole_at(&self, slot: SignatureSlot) -> Option<usize> {
        match slot {
            SignatureSlot::Parameter(position) => {
                self.whole_parameters.get(position).copied().flatten()
            }
            SignatureSlot::Result => self.whole_result,
        }
    }

    pub(super) fn contexts(
        &self,
        certainties: &[Certainty],
        outer: TypeContext,
    ) -> Vec<TypeContext> {
        (0..certainties.len())
            .map(|position| {
                if self.is_open(position, certainties, outer) {
                    TypeContext::Unknown
                } else {
                    TypeContext::Known
                }
            })
            .collect()
    }

    fn is_open(&self, position: usize, certainties: &[Certainty], outer: TypeContext) -> bool {
        self.parameters.get(position).is_some_and(|generics| {
            generics
                .iter()
                .any(|generic| !self.is_fixed(*generic, position, certainties, outer))
        })
    }

    fn is_fixed(
        &self,
        generic: usize,
        position: usize,
        certainties: &[Certainty],
        outer: TypeContext,
    ) -> bool {
        let by_result = outer == TypeContext::Known && self.result.contains(&generic);
        by_result || self.anchor(generic, certainties) != Some(position)
    }

    fn anchor(&self, generic: usize, certainties: &[Certainty]) -> Option<usize> {
        TypeAnchor::among(
            self.parameters
                .iter()
                .zip(certainties)
                .enumerate()
                .filter(|(_, (generics, _))| generics.contains(&generic))
                .map(|(position, (_, certainty))| (position, *certainty)),
        )
    }
}
