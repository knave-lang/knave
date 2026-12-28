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
        let mut problems = Self::problems_in(&program).distinct();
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
                program.implementor_holds_lifetime(&implementation.implementor)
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
                && self.leaves_result_untied(&MethodSignature {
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

    fn leaves_result_untied(&self, method: &MethodSignature) -> bool {
        let lifetimes = (self.program.ownership.method_lifetimes).of(method.definition.binding);
        SharedLifetimes::new(self.program)
            .result_tie_of_method(method, &lifetimes)
            .is_untied()
    }
}
