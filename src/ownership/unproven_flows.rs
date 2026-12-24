use super::shared_referents::SharedReferents;
use super::tied_parts::TiedParts;
use crate::core::{BindingId, PrimitiveType};
use crate::types::{
    Borrow, DefinitionTable, ResultRegions, Type, TypedArgument, TypedDefinition, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct UnprovenFlows<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    referents: SharedReferents<'p>,
}

pub struct UnprovenStore {
    pub target: BindingId,
    pub values: Vec<usize>,
}

impl<'p> UnprovenFlows<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            referents: SharedReferents::new(program),
        }
    }

    pub fn referents(&self) -> &SharedReferents<'p> {
        &self.referents
    }

    pub fn into_the_result(&self, callee: &TypedExpr) -> Vec<usize> {
        let Some((parameters, result)) = Self::signature(&callee.ty) else {
            return Vec::new();
        };
        (parameters.iter().enumerate())
            .filter(|(_, parameter)| {
                self.referents.may_pass(parameter, result)
                    || (result.holds_function() && !Self::is_scalar(parameter.referent()))
            })
            .map(|(position, _)| position)
            .filter(|position| self.is_a_gap_of_the_tie_analysis(callee, *position))
            .collect()
    }

    pub fn past_the_function(&self, callee: &TypedExpr) -> Vec<usize> {
        let ties_its_parameters = Self::local_closure(callee).is_some_and(|closure| {
            self.program
                .ownership
                .borrowing_lambdas
                .contains_key(&closure)
        });
        if ties_its_parameters {
            self.into_the_result(callee)
        } else {
            Vec::new()
        }
    }

    pub fn into_a_target(&self, arguments: &[TypedArgument]) -> Option<UnprovenStore> {
        let changed = arguments
            .iter()
            .find(|argument| Self::is_changed(argument))?;
        let target = changed.value.place_root()?;
        let contents = Self::behind_references(&changed.value.ty);
        let values = (arguments.iter().enumerate())
            .filter(|(_, argument)| !std::ptr::eq(*argument, changed))
            .filter(|(_, argument)| self.referents.may_pass(&argument.value.ty, contents))
            .map(|(position, _)| position)
            .collect();
        Some(UnprovenStore { target, values })
    }

    pub fn local_closure(callee: &TypedExpr) -> Option<BindingId> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(closure)) => Some(closure),
            _ => None,
        }
    }

    fn behind_references(ty: &Type) -> &Type {
        if ty.is_reference() {
            Self::behind_references(ty.referent())
        } else {
            ty
        }
    }

    fn is_changed(argument: &TypedArgument) -> bool {
        matches!(argument.borrow, Borrow::Mutable | Borrow::Reborrow)
            || matches!(argument.value.ty, Type::Mut(..))
    }

    fn is_a_gap_of_the_tie_analysis(&self, callee: &TypedExpr, position: usize) -> bool {
        let Some(definition) = self.definitions.called_definition(callee) else {
            return Self::local_closure(callee).is_some()
                || self.inline_template_may_keep(callee, position);
        };
        let Some((parameters, result)) = Self::signature(&definition.value.ty) else {
            return true;
        };
        if self.is_kept_by_a_returned_function(definition, position) {
            return true;
        }
        let takes_a_function =
            (parameters.iter()).any(|parameter| matches!(parameter, Type::Function(..)));
        (takes_a_function && !result.holds_function())
            || TiedParts::of_result(result).ties_only_part_of(&parameters[position])
            || Self::shares_a_type_parameter(&parameters[position], result)
    }

    fn inline_template_may_keep(&self, callee: &TypedExpr, position: usize) -> bool {
        if matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(_))) {
            return false;
        }
        Self::signature(&callee.ty).is_some_and(|(parameters, _)| {
            let passed = Self::behind_references(&parameters[position]);
            self.program.type_holds_borrow(passed)
        })
    }

    fn is_kept_by_a_returned_function(
        &self,
        definition: &TypedDefinition,
        position: usize,
    ) -> bool {
        definition.value.lambda_value().is_some_and(|lambda| {
            ResultRegions::of(&self.program.ownership.regions, lambda)
                .kept()
                .contains(&lambda.params[position].binding)
        })
    }

    fn is_scalar(ty: &Type) -> bool {
        matches!(ty, Type::Primitive(primitive)
            if !matches!(primitive, PrimitiveType::String | PrimitiveType::Str))
    }

    fn shares_a_type_parameter(parameter: &Type, result: &Type) -> bool {
        match parameter {
            Type::Generic(generic) => result.mentions(*generic),
            _ => (parameter.parts().into_iter())
                .any(|part| Self::shares_a_type_parameter(part, result)),
        }
    }

    fn signature(ty: &Type) -> Option<(&[Type], &Type)> {
        match ty {
            Type::Function(_, parameters, result) => Some((parameters, result)),
            _ => None,
        }
    }
}
