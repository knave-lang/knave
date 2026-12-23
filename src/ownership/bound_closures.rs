use super::aliases::LetAliases;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, Type, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedProgram,
};

pub(super) struct BoundClosures<'c, 'e> {
    program: &'c TypedProgram,
    aliases: &'c LetAliases<'e>,
}

impl<'c, 'e> BoundClosures<'c, 'e> {
    pub(super) fn new(program: &'c TypedProgram, aliases: &'c LetAliases<'e>) -> Self {
        Self { program, aliases }
    }

    pub(super) fn of(
        &self,
        name: BindingId,
        value: &'e TypedExpr,
    ) -> Vec<(BindingId, &'e TypedLambda)> {
        match &value.kind {
            TypedExprKind::Fn(closure) => vec![(name, closure.as_ref())],
            TypedExprKind::Leaf(TypedLeaf::Local(alias)) => match self.aliases.resolve(value) {
                resolved if std::ptr::eq(resolved, value) => Vec::new(),
                resolved => self.of(self.origin(*alias), resolved),
            },
            TypedExprKind::Control(control) => (Self::results(control).into_iter())
                .flat_map(|result| self.of(name, result))
                .collect(),
            TypedExprKind::Call(callee, arguments) if matches!(value.ty, Type::Function(..)) => {
                (self.returned_positions(callee).into_iter())
                    .filter_map(|position| arguments.get(position))
                    .flat_map(|argument| self.of(name, &argument.value))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn origin(&self, alias: BindingId) -> BindingId {
        let links = self.aliases.links(alias);
        links.last().map_or(alias, |link| link.target)
    }

    fn returned_positions(&self, callee: &TypedExpr) -> Vec<usize> {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = callee.kind else {
            return Vec::new();
        };
        let definitions = DefinitionTable::of(self.program);
        let declared = (definitions.definition(function)).map(|definition| &definition.scheme.body);
        match declared {
            Some(Type::Function(_, parameters, result)) if matches!(**result, Type::Generic(_)) => {
                (0..parameters.len())
                    .filter(|position| parameters[*position] == **result)
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn results(control: &'e TypedControl) -> Vec<&'e TypedExpr> {
        match control {
            TypedControl::Block(block) => block.tail().into_iter().collect(),
            TypedControl::If(_, then, otherwise) => vec![then.as_ref(), otherwise.as_ref()],
            TypedControl::Match(matched) => (matched.arms.iter())
                .filter_map(|arm| arm.body.tail())
                .collect(),
        }
    }
}
