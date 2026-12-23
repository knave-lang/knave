use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::loan_slots::{CompilerSignature, Signature, SignatureLinks, SlotLinks, TypeSlots};
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, ParameterRole, Pipelines, Regions, ResultRegions, TemplateTies, Type,
    TypeLifetimes, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub struct ResultTies<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    ties_by_function: RefCell<FxHashMap<BindingId, TemplateTies>>,
    links_by_parameter: RefCell<FxHashMap<(BindingId, usize), Rc<SlotLinks>>>,
}

impl<'p> ResultTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            ties_by_function: RefCell::default(),
            links_by_parameter: RefCell::default(),
        }
    }

    pub fn of(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        match self.called_function(callee) {
            Some((definition, lambda)) => Some(self.remembered_ties(definition, lambda)),
            None => self
                .program
                .template_borrows
                .read_template(callee, None, |_, ties| ties.cloned()),
        }
    }

    pub fn links(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks> {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = callee.kind else {
            return Rc::new(self.signature_links(callee, position));
        };
        let parameter = (function, position);
        if let Some(known) = self.links_by_parameter.borrow().get(&parameter) {
            return Rc::clone(known);
        }
        let links = Rc::new(self.signature_links(callee, position));
        self.links_by_parameter
            .borrow_mut()
            .insert(parameter, Rc::clone(&links));
        links
    }

    fn signature_links(&self, callee: &TypedExpr, position: usize) -> SlotLinks {
        if let Some(known) = self.compiler_signature(callee) {
            return self.links_of(&known.signature(), position);
        }
        self.signature(callee)
            .map_or_else(SlotLinks::everywhere, |signature| {
                self.links_of(&signature, position)
            })
    }

    fn links_of(&self, signature: &Signature, position: usize) -> SlotLinks {
        SignatureLinks::new(signature, TypeSlots::new(self.program)).parameter_links(position)
    }

    fn compiler_signature(&self, callee: &TypedExpr) -> Option<CompilerSignature> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) if !template.has_written_type() => {
                CompilerSignature::of(&template.template, &callee.ty)
            }
            _ => None,
        }
    }

    fn signature<'s>(&self, callee: &'s TypedExpr) -> Option<Signature<'s>>
    where
        'p: 's,
    {
        if let Some((definition, lambda)) = self.called_function(callee) {
            return Some(Signature {
                parameters: lambda
                    .params
                    .iter()
                    .map(|parameter| &parameter.ty)
                    .collect(),
                result: Self::tying_result(definition, lambda)?,
            });
        }
        Signature::of(self.declared_type(callee).unwrap_or(&callee.ty))
    }

    fn declared_type(&self, callee: &TypedExpr) -> Option<&'p Type> {
        let scheme = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                self.program.template_borrows.inline().signature(template)?
            }
            _ => &self.definitions.called_definition(callee)?.scheme,
        };
        Some(&scheme.body)
    }

    pub fn opaque_result_captures(
        &self,
        callee: &TypedExpr,
        can_keep_a_closure: impl Fn(&Type) -> bool,
    ) -> Vec<usize> {
        let Some(parameters) = self.parameters_beside_an_opaque_result(callee, &can_keep_a_closure)
        else {
            return Vec::new();
        };
        let pipelines = Pipelines::new(self.program.declarations.types().rust_types());
        let captures_every_lifetime = pipelines.has_an_impl_parameter(parameters);
        parameters
            .iter()
            .enumerate()
            .filter(|(_, parameter)| {
                can_keep_a_closure(parameter)
                    || matches!(parameter, Type::Generic(_))
                    || (captures_every_lifetime && parameter.is_reference())
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn parameters_beside_an_opaque_result(
        &self,
        callee: &TypedExpr,
        can_keep_a_closure: &impl Fn(&Type) -> bool,
    ) -> Option<&'p [Type]> {
        let definition = self.definitions.called_definition(callee)?;
        let Type::Function(_, parameters, result) = &definition.value.ty else {
            return None;
        };
        can_keep_a_closure(result).then_some(parameters.as_slice())
    }

    fn called_function(
        &self,
        callee: &TypedExpr,
    ) -> Option<(&'p TypedDefinition, &'p TypedLambda)> {
        let definition = self.definitions.called_definition(callee)?;
        Some((definition, definition.value.lambda_value()?))
    }

    fn remembered_ties(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> TemplateTies {
        if let Some(known) = self.ties_by_function.borrow().get(&definition.binding) {
            return known.clone();
        }
        let ties = self.function_ties(definition, lambda);
        self.ties_by_function
            .borrow_mut()
            .insert(definition.binding, ties.clone());
        ties
    }

    fn function_ties(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> TemplateTies {
        let Some(result) = Self::tying_result(definition, lambda) else {
            return TemplateTies::default();
        };
        let mut lent = self.signature_lent(lambda, result);
        if Self::written_result(definition).is_none() {
            lent.extend(self.sharing_positions(lambda, result));
        }
        TemplateTies::new(&lent, &[])
    }

    fn tying_result<'d>(
        definition: &'d TypedDefinition,
        lambda: &'d TypedLambda,
    ) -> Option<&'d Type> {
        Self::written_result(definition).or_else(|| lambda.body.tail().map(|tail| &tail.ty))
    }

    fn written_result(definition: &TypedDefinition) -> Option<&Type> {
        let Type::Function(_, _, result) = &definition.value.ty else {
            return None;
        };
        TypeLifetimes::of(result)
            .names_written()
            .then_some(result.as_ref())
    }

    fn sharing_positions(&self, lambda: &TypedLambda, result: &Type) -> Vec<usize> {
        let flows = self.regions().of(ParameterRole::FlowsToResult, lambda);
        let sharing = self.sharing_while_borrowing(lambda, result);
        lambda
            .params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| {
                flows.contains(&parameter.binding)
                    || (sharing.contains(&parameter.binding)
                        && self.program.type_holds_borrow(&parameter.ty))
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn sharing_while_borrowing(&self, lambda: &TypedLambda, result: &Type) -> FxHashSet<BindingId> {
        if self.program.type_holds_borrow(result) {
            let regions = ResultRegions::of(self.regions(), lambda);
            let store_only = regions.store_only_targets();
            let mut sharing = regions.sharing();
            sharing.retain(|binding| !store_only.contains(binding));
            sharing
        } else {
            FxHashSet::default()
        }
    }

    fn signature_lent(&self, lambda: &TypedLambda, result: &Type) -> Vec<usize> {
        let lending = self.lending_parameters(lambda);
        let types: Vec<&Type> = lending.iter().map(|(_, ty)| *ty).collect();
        TemplateTies::lent_positions(&types, result)
            .unwrap_or_default()
            .into_iter()
            .map(|index| lending[index].0)
            .collect()
    }

    fn lending_parameters<'l>(&self, lambda: &'l TypedLambda) -> Vec<(usize, &'l Type)> {
        ResultRegions::of(self.regions(), lambda)
            .lending_positions()
            .into_iter()
            .map(|position| (position, &lambda.params[position].ty))
            .collect()
    }

    fn regions(&self) -> &'p Regions {
        &self.program.ownership.regions
    }
}
