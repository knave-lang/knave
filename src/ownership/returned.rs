mod argument_parts;
mod borrow_path;
mod bound_values;
mod call_flow;
mod computed_results;
mod computed_values;
mod direct_loans;
mod direct_walk;
mod emitted_value;
mod generic_flow;
mod generic_flows;
mod local_borrow_in_run;
mod local_borrows_in_run;
mod method_ties;
mod named_functions;
mod nested_lambdas;
mod returned_argument;
mod returned_arguments;
mod returned_callback;
mod returned_calls;
mod returned_problems;
mod returned_temporaries;
mod returned_values;
mod returned_walk;
mod returning_function;
mod running_callees;
mod running_definitions;
mod running_functions;
mod unread_arguments;

pub use local_borrow_in_run::{DroppedStorage, LocalBorrowInRun};
pub use local_borrows_in_run::LocalBorrowsInRun;
pub use returned_problems::ReturnedProblems;
pub use returned_temporaries::ReturnedTemporaries;

use rustc_hash::FxHashSet;

use super::lent_borrows::LentBorrows;
use super::local_borrows::{BorrowHolder, DroppedBorrow, LocalBorrows};
use super::parameter_owner::ParameterOwner;
use super::problems::{BorrowedStorage, OwnershipProblems};
use super::promoted_constants::PromotedConstants;
use super::slots::DeclaredSlots;
use crate::core::{BindingId, FieldLabel, PrimitiveType};
use crate::diagnostic::Diagnostic;
use crate::types::{
    DefinitionTable, NameDisplay, PastedType, RustType, Type, TypeDisplay, TypePaster,
    TypedDefinition, TypedExprKind, TypedLambda, TypedProgram,
};
use nested_lambdas::NestedLambdas;

pub struct ReturnedBorrows<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    slots: DeclaredSlots<'p>,
    owners_of_borrowing_closures: FxHashSet<BindingId>,
    constants: PromotedConstants<'p>,
}

impl<'p> ReturnedBorrows<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            slots: DeclaredSlots::new(program),
            owners_of_borrowing_closures: BorrowingClosures { program }.owners(),
            constants: PromotedConstants::new(program),
        }
    }

    pub fn check_definition(&self, definition: &'p TypedDefinition) -> ReturnedProblems<'p> {
        let local_borrows = self
            .checked_functions(definition)
            .into_iter()
            .filter_map(|(lambda, owner)| self.check(lambda, owner))
            .collect();
        ReturnedProblems::new(local_borrows, self.lent_borrows(definition))
    }

    fn lent_borrows(&self, definition: &TypedDefinition) -> Vec<Diagnostic> {
        if self.owns_borrowing_closures(definition) || self.refuses_a_closure(definition) {
            return LentBorrows::new(self.program, self.definitions).check_definition(definition);
        }
        Vec::new()
    }

    fn checked_functions<'d>(
        &self,
        definition: &'d TypedDefinition,
    ) -> Vec<(&'d TypedLambda, ParameterOwner)> {
        let function =
            Self::function_of(definition).map(|lambda| (lambda, ParameterOwner::Function));
        function
            .into_iter()
            .chain(self.closures_to_check(definition))
            .collect()
    }

    fn function_of(definition: &TypedDefinition) -> Option<&TypedLambda> {
        match &definition.value.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        }
    }

    fn closures_to_check<'d>(
        &self,
        definition: &'d TypedDefinition,
    ) -> Vec<(&'d TypedLambda, ParameterOwner)> {
        if self.owns_borrowing_closures(definition) {
            return NestedLambdas::inside(&definition.value, &self.program.templates.borrows)
                .with_owners();
        }
        Vec::new()
    }

    fn refuses_a_closure(&self, definition: &TypedDefinition) -> bool {
        let forms = self.program.ownership.regions.closure_forms();
        forms.refusing_definitions.contains(&definition.binding)
    }

    fn owns_borrowing_closures(&self, definition: &TypedDefinition) -> bool {
        self.owners_of_borrowing_closures
            .contains(&definition.binding)
    }

    fn check(
        &self,
        lambda: &'p TypedLambda,
        owner: ParameterOwner,
    ) -> Option<LocalBorrowInRun<'p>> {
        let tail = LocalBorrows::tail_of(&lambda.body)?;
        let found = LocalBorrows::dropped_in(lambda, owner, self.constants).returned(tail)?;
        let storage = found.holders.iter().find_map(|holder| self.storage(holder));
        let DroppedBorrow { dropped, borrowed } = found.borrow;
        let diagnostic = match storage {
            Some(storage) => OwnershipProblems::stored_local_borrow(found.span, &dropped, &storage),
            None => OwnershipProblems::local_borrow(found.span, &dropped),
        };
        Some(LocalBorrowInRun {
            dropped: DroppedStorage::of(borrowed),
            diagnostic,
        })
    }

    fn storage(&self, holder: &BorrowHolder) -> Option<BorrowedStorage> {
        match holder {
            BorrowHolder::Field(owner, label) => self.field_storage(*owner, label),
            BorrowHolder::Payload(variant, position) => self.payload_storage(*variant, *position),
        }
    }

    fn field_storage(&self, owner: BindingId, label: &FieldLabel) -> Option<BorrowedStorage> {
        let slot = self.slots.field(owner, label)?;
        Some(BorrowedStorage::Field {
            field: slot.name.to_string(),
            owner: self.shown_owner(slot.owner),
            owned: self.owned(slot.declared)?,
            declared: slot.span,
        })
    }

    fn payload_storage(&self, variant: BindingId, position: usize) -> Option<BorrowedStorage> {
        let slot = self.slots.payload(variant, position)?;
        let owner = self.shown_owner(slot.owner);
        let owned = self.owned(slot.declared)?;
        Some(match self.slots.payload_label(variant, position) {
            Some(field) => BorrowedStorage::NamedPayload {
                field: field.to_string(),
                variant: slot.name.to_string(),
                owner,
                owned,
                declared: slot.span,
            },
            None => BorrowedStorage::Payload {
                variant: slot.name.to_string(),
                owner,
                owned,
                declared: slot.span,
            },
        })
    }

    fn owned(&self, declared: &Type) -> Option<PastedType> {
        let owned = self.owned_type(declared)?;
        let declares_borrow = declared.holds_reference() && !owned.holds_reference();
        declares_borrow.then(|| TypePaster::paste_as_code(&self.display(), &owned))
    }

    fn owned_type(&self, ty: &Type) -> Option<Type> {
        match ty {
            Type::Ref(_, viewed) | Type::Mut(_, viewed) => self.owned_view(viewed),
            Type::Named(binding, arguments) => {
                Some(Type::Named(*binding, self.owned_types(arguments)?))
            }
            other => Some(other.clone()),
        }
    }

    fn owned_view(&self, viewed: &Type) -> Option<Type> {
        match viewed {
            Type::Primitive(PrimitiveType::Str) => Some(Type::Primitive(PrimitiveType::String)),
            Type::Named(slice, elements)
                if self
                    .program
                    .declarations
                    .types()
                    .rust_types()
                    .is_slice(*slice) =>
            {
                Some(Type::Named(self.vector()?, self.owned_types(elements)?))
            }
            other => self.owned_type(other),
        }
    }

    fn owned_types(&self, types: &[Type]) -> Option<Vec<Type>> {
        types.iter().map(|ty| self.owned_type(ty)).collect()
    }

    fn vector(&self) -> Option<BindingId> {
        self.program
            .declarations
            .types()
            .rust_types()
            .binding_with_template(RustType::VECTOR_TEMPLATE)
    }

    fn shown_owner(&self, owner: BindingId) -> String {
        NameDisplay::new(&self.program.bindings).show(owner)
    }

    fn display(&self) -> TypeDisplay<'p> {
        TypeDisplay::new(&self.program.bindings, &self.program.generics)
    }
}

struct BorrowingClosures<'p> {
    program: &'p TypedProgram,
}

impl BorrowingClosures<'_> {
    fn owners(&self) -> FxHashSet<BindingId> {
        self.program
            .closure_types
            .iter()
            .filter(|closure| self.can_return_borrow(&closure.ty))
            .map(|closure| closure.definition)
            .collect()
    }

    fn can_return_borrow(&self, closure: &Type) -> bool {
        matches!(closure, Type::Function(_, _, result)
            if result.holds_reference() || self.names_borrowing_type(result))
    }

    fn names_borrowing_type(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _) if self.program.definition_holds_borrow(*binding))
            || ty
                .parts()
                .into_iter()
                .any(|part| self.names_borrowing_type(part))
    }
}
