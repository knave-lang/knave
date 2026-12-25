use super::held_lends::HeldLends;
use super::lent_fields::LentFields;
use crate::ownership::aliases::LetAliases;
use crate::types::{DefinitionTable, PassedCall, Type, TypedDefinition, TypedExpr};

pub struct LentArguments<'r, 'p> {
    definitions: &'r DefinitionTable<'p>,
    fields: &'r LentFields<'p>,
    aliases: LetAliases<'p>,
}

impl<'r, 'p> LentArguments<'r, 'p> {
    pub fn within(
        definition: &'p TypedDefinition,
        definitions: &'r DefinitionTable<'p>,
        fields: &'r LentFields<'p>,
    ) -> Self {
        Self {
            definitions,
            fields,
            aliases: LetAliases::unannotated_in(&definition.value),
        }
    }

    pub fn are_passed_in(&self, expr: &'p TypedExpr) -> bool {
        PassedCall::of(expr).is_some_and(|call| self.are_passed_by(&call))
            || (expr.children().into_iter()).any(|child| self.are_passed_in(child))
    }

    pub fn of(&self, call: &PassedCall<'p>) -> HeldLends<'p> {
        (self.shared_groups(call).into_iter())
            .filter(|group| self.is_lent_only_by_field_reads(group))
            .map(|group| self.lent_by(&group))
            .fold(HeldLends::default(), HeldLends::merged)
    }

    pub fn called_definition(&self, callee: &'p TypedExpr) -> Option<&'p TypedDefinition> {
        self.definitions
            .called_definition(self.aliases.resolve(callee))
    }

    fn are_passed_by(&self, call: &PassedCall<'p>) -> bool {
        (call.arguments.iter()).any(|argument| self.fields.include(&argument.value))
            && (self.shared_groups(call).iter())
                .any(|group| self.is_lent_only_by_field_reads(group))
    }

    fn shared_groups(&self, call: &PassedCall<'p>) -> Vec<Vec<&'p TypedExpr>> {
        let declared = (self.called_definition(call.callee))
            .and_then(|definition| definition.value.ty.parameters())
            .unwrap_or_default();
        let mut groups: Vec<(&Type, Vec<&'p TypedExpr>)> = Vec::new();
        for (parameter, argument) in declared.iter().zip(call.arguments) {
            if !matches!(parameter, Type::Generic(_)) {
                continue;
            }
            match groups.iter_mut().find(|(shared, _)| *shared == parameter) {
                Some((_, group)) => group.push(&argument.value),
                None => groups.push((parameter, vec![&argument.value])),
            }
        }
        groups.into_iter().map(|(_, group)| group).collect()
    }

    fn is_lent_only_by_field_reads(&self, group: &[&TypedExpr]) -> bool {
        group.len() > 1
            && group.iter().any(|argument| self.fields.include(argument))
            && (group.iter())
                .all(|argument| self.fields.include(argument) || !argument.ty.is_reference())
    }

    fn lent_by(&self, group: &[&'p TypedExpr]) -> HeldLends<'p> {
        let (arguments, owners) =
            (group.iter().copied()).partition(|argument| self.fields.include(argument));
        HeldLends {
            arguments,
            owners,
            ..HeldLends::default()
        }
    }
}
