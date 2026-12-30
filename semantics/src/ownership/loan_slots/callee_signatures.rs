use super::compiler_signature::CompilerSignature;
use super::function_links::{FlowSource, PassedFunctions};
use super::function_result::FunctionResult;
use super::signature_links::{ElidedLifetimes, Signature, SignatureLinks};
use super::slot_links::SlotLinks;
use super::type_slots::TypeSlots;
use crate::core::BindingId;
use crate::ownership::block_calls::TraitMethodCallee;
use crate::types::{
    DefinitionTable, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedProgram,
};

pub struct CalleeSignatures<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    slots: TypeSlots<'p>,
}

impl<'p> CalleeSignatures<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            slots: TypeSlots::new(program),
        }
    }

    pub fn links(&self, callee: &TypedExpr, position: usize) -> SlotLinks {
        if let Some(known) = self.compiler_signature(callee) {
            return self.resolved(&known.signature()).parameter_links(position);
        }
        self.merged_links(callee, |signature| signature.parameter_links(position))
    }

    pub fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        if let Some(known) = self.compiler_signature(callee) {
            return known.leaves_out(position);
        }
        let signatures = self.signatures(callee);
        !signatures.is_empty()
            && (signatures.iter()).all(|signature| self.resolved(signature).leave_out(position))
    }

    pub fn lends_a_written_mut_at_the_call(&self, callee: &TypedExpr, position: usize) -> bool {
        if let Some(method) = TraitMethodCallee::method(self.program, callee) {
            return self.is_receiver(method, position);
        }
        !self.program.templates.borrows.is_template(callee)
            || self.is_declared_mut(callee, position)
    }

    fn is_receiver(&self, method: BindingId, position: usize) -> bool {
        let methods = self.program.declarations.traits().methods();
        let has_a_receiver = (methods.get(&method)).is_some_and(|info| info.receiver.is_some());
        position == 0 && has_a_receiver
    }

    fn is_declared_mut(&self, template: &TypedExpr, position: usize) -> bool {
        (self.signatures(template).iter())
            .all(|signature| matches!(signature.parameters.get(position), Some(Type::Mut(..))))
    }

    pub fn function_ties_only_part_of(&self, callee: &TypedExpr, position: usize) -> bool {
        self.function(callee)
            .and_then(|(definition, lambda)| Self::function_signature(definition, lambda))
            .is_some_and(|signature| self.resolved(&signature).tie_only_part_of(position))
    }

    pub fn links_through(
        &self,
        callee: &TypedExpr,
        source: FlowSource,
        passed: &PassedFunctions,
    ) -> SlotLinks {
        self.merged_links(callee, |signature| {
            signature.through(passed).links_from(source)
        })
    }

    fn merged_links(
        &self,
        callee: &TypedExpr,
        read: impl Fn(SignatureLinks<'_, 'p>) -> SlotLinks,
    ) -> SlotLinks {
        self.signatures(callee)
            .iter()
            .map(|signature| read(self.resolved(signature)))
            .reduce(SlotLinks::merged)
            .unwrap_or_else(SlotLinks::everywhere)
    }

    pub fn definition(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        self.definitions.called_definition(callee)
    }

    pub fn function(&self, callee: &TypedExpr) -> Option<(&'p TypedDefinition, &'p TypedLambda)> {
        (self.definition(callee)).and_then(TypedDefinition::with_lambda)
    }

    fn resolved<'s>(&self, signature: &Signature<'s>) -> SignatureLinks<'s, 'p> {
        SignatureLinks::new(signature, self.slots)
    }

    fn compiler_signature(&self, callee: &TypedExpr) -> Option<CompilerSignature> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) if !template.has_written_type() => {
                CompilerSignature::of(&template.template, &callee.ty)
            }
            _ => None,
        }
    }

    fn signatures<'s>(&self, callee: &'s TypedExpr) -> Vec<Signature<'s>>
    where
        'p: 's,
    {
        if let Some((definition, lambda)) = self.function(callee) {
            return Self::function_signature(definition, lambda)
                .into_iter()
                .collect();
        }
        let declared = self.declared_types(callee);
        if declared.is_empty() {
            return Signature::of_template(&callee.ty).into_iter().collect();
        }
        declared
            .into_iter()
            .filter_map(Signature::of_template)
            .collect()
    }

    fn function_signature<'d>(
        definition: &'d TypedDefinition,
        lambda: &'d TypedLambda,
    ) -> Option<Signature<'d>> {
        Some(Signature {
            parameters: lambda
                .params
                .iter()
                .map(|parameter| &parameter.ty)
                .collect(),
            result: FunctionResult::of(definition).tying(lambda)?,
            elided: ElidedLifetimes::AreOne,
        })
    }

    fn declared_types(&self, callee: &TypedExpr) -> Vec<&'p Type> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                let templates = self.program.templates.borrows.inline();
                let signatures = templates.signatures(template).iter();
                signatures.map(|scheme| &scheme.body).collect()
            }
            _ => self
                .definition(callee)
                .map(|definition| &definition.scheme.body)
                .into_iter()
                .collect(),
        }
    }
}
