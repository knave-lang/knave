use super::declared_signatures::DeclaredSignatures;
use super::method_signature::MethodSignature;
use super::shared_lifetimes::SharedLifetimes;
use super::untied_borrows::{ShownMethod, UntiedBorrows};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{DefinitionTable, Type, TypedImplMethod, TypedProgram, TypedTraitImpl};

pub struct UntiedImplementors<'a> {
    program: &'a TypedProgram,
    definitions: DefinitionTable<'a>,
}

impl<'a> UntiedImplementors<'a> {
    pub fn check(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        let mut problems = Self::problems_in(&program);
        if problems.is_empty() {
            return Ok(program);
        }
        problems.extend(program.warnings);
        Err(problems)
    }

    fn problems_in(program: &TypedProgram) -> Diagnostics {
        let borrowing = Self::borrowing_impls(program);
        if borrowing.is_empty() {
            return Diagnostics::default();
        }
        UntiedImplementors {
            program,
            definitions: DefinitionTable::of(program),
        }
        .problems_among(&borrowing)
    }

    fn borrowing_impls(program: &TypedProgram) -> Vec<&TypedTraitImpl> {
        (program.declarations.traits().impls().iter())
            .filter(|implementation| {
                matches!(&implementation.implementor, Type::Named(binding, _)
                    if program.has_lifetime_parameter(*binding))
            })
            .collect()
    }

    fn problems_among(&self, borrowing: &[&TypedTraitImpl]) -> Diagnostics {
        (borrowing.iter())
            .flat_map(|implementation| {
                (implementation.methods.iter())
                    .filter_map(|method| self.problem(implementation, method))
            })
            .collect()
    }

    fn problem(
        &self,
        implementation: &TypedTraitImpl,
        method: &TypedImplMethod,
    ) -> Option<Diagnostic> {
        let (definition, lambda) = (self.definitions.definition(method.binding)?).with_lambda()?;
        let declared = DeclaredSignatures::new(self.program, &self.definitions)
            .in_trait(implementation.trait_binding, method.binding)?;
        let signature = declared.naming_self(&definition.value.ty);
        let Type::Function(_, parameters, result) = &signature else {
            return None;
        };
        let shown = ShownMethod {
            binding: method.binding,
            lambda,
            parameters,
            result,
            signature: &signature,
            static_result: self.program.type_holds_borrow(result)
                && !self.ties_result(&MethodSignature {
                    definition,
                    ty: &signature,
                    receiver: method.receiver,
                }),
        };
        UntiedBorrows::new(
            self.program,
            &implementation.implementor,
            declared.self_generic(),
        )
        .check(&shown)
    }

    fn ties_result(&self, method: &MethodSignature) -> bool {
        let shared = SharedLifetimes::new(self.program);
        let lifetimes = (self.program.ownership.method_lifetimes).of(method.definition.binding);
        shared.can_lend_to_result(method.ty.parameters().unwrap_or_default())
            || shared.is_named_by_method(method, &lifetimes)
    }
}
