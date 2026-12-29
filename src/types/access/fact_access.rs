use std::rc::Rc;

use super::{BindingAccess, DeclarationAccess, SubstitutionAccess};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::borrowed_items::{ArgumentSite, BorrowedItemsHelp};
use crate::types::borrowed_items_sources::BorrowedItemsSources;
use crate::types::bounds::BoundOrigins;
use crate::types::collected_facts::CollectedFacts;
use crate::types::collection_assumption::CollectionAssumption;
use crate::types::copy::copying_use::CopyingUse;
use crate::types::copy_requirement::CopyRequirement;
use crate::types::expected_borrow::ExpectedBorrow;
use crate::types::field_copies::CopyContext;
use crate::types::forms::{
    BorrowedItemsExplanations, CalleeParameterFacts, ChangeNotes, ChangedArguments,
    ChangedParameters, CollectionAssumptions, CopyDemands, CopyOnlyUnknowns, CopyTypes, CopyValues,
    ExpectedBorrows, FieldMoves, LiteralParameterDefaults, MacroOriginLookups, Obligations,
    PastedTypes, PlaceReads, PlainTypeDisplays, ProgramRustTypeLookups, SmallCopies,
    StringViewRules, TypeArguments,
};
use crate::types::literal_defaults::LiteralDefault;
use crate::types::literal_parameters::LiteralParameters;
use crate::types::literal_state::LiteralState;
use crate::types::passing::{self, PassingFacts, PassingTables};
use crate::types::pasted_type::PastedType;
use crate::types::place_types::PlaceTypes;
use crate::types::string_views::StringViews;
use crate::types::ty::{Type, TypeVar};
use crate::types::type_arities::TypeArities;
use crate::types::type_paster::TypePaster;
use crate::types::typed::TypedExpr;
use crate::types::unifier::Unifier;

pub(in crate::types) trait FactAccess {
    fn collected(&self) -> &CollectedFacts;
    fn copies_mut(&mut self) -> &mut CopyContext;
    fn changed_parameters_mut(&mut self) -> &mut passing::ChangedParameters;
    fn literals_beside_unifier(&mut self) -> (&mut LiteralState, &Unifier);
    fn arities_beside_unifier(&mut self) -> (&TypeArities, &mut Unifier);
    fn passing_tables(&self) -> PassingTables<'_>;
    fn passing_facts(&self) -> PassingFacts<'_>;
    fn place_types(&self) -> PlaceTypes<'_>;
}

impl<C: FactAccess> MacroOriginLookups for C {
    fn macro_name(&self, span: Span) -> Option<Rc<str>> {
        self.collected().call_origins.macro_name(span)
    }
}

impl<C: FactAccess> CalleeParameterFacts for C {
    fn written_at(&self, function: BindingId, position: usize) -> bool {
        (self.collected().checking_facts.written_parameters).written_at(function, position)
    }

    fn lent_to<'t>(&self, function: BindingId, lent: &'t Type) -> &'t Type {
        self.collected().copies.copied.lent_to(function, lent)
    }

    fn written_parameter_count(&self, function: BindingId) -> usize {
        (self.collected().checking_facts.written_parameters).written_parameter_count(function)
    }

    fn literal_default(&self, function: BindingId, position: usize) -> Option<&LiteralDefault> {
        (self.collected().literals.literal_defaults()).get(function, position)
    }

    fn assumed_collection(
        &self,
        function: BindingId,
        position: usize,
    ) -> Option<CollectionAssumption> {
        (self.collected().literals).assumed_collection(function, position)
    }
}

impl<C: FactAccess> CollectionAssumptions for C {
    fn assume_unknown_collection(&mut self, target: &TypedExpr, assumption: CollectionAssumption) {
        let (literals, unifier) = self.literals_beside_unifier();
        literals.assume_unknown_collection(target, assumption, unifier);
    }
}

impl<C: FactAccess + SubstitutionAccess> CopyDemands for C {
    fn copying_use(&self, binding: BindingId) -> Option<CopyingUse> {
        self.collected().literals.copying_use(binding)
    }
}

impl<C: FactAccess> LiteralParameterDefaults for C {
    fn defaults_literal_parameters(&self) -> bool {
        self.collected().literals.literal_parameters() == LiteralParameters::Default
    }
}

impl<C: FactAccess> ChangedArguments for C {
    fn changes_argument_at(&self, callee: &TypedExpr, position: usize) -> bool {
        let modes = &self.collected().checking_facts.vector_modes;
        modes.changes_argument_at(callee, position)
    }
}

impl<C: FactAccess> ChangedParameters for C {
    fn changes_parameter_at(&self, function: BindingId, position: usize) -> bool {
        (self.collected().checking_facts.changed_parameters).include(function, position)
    }
}

impl<C: FactAccess> ChangeNotes for C {
    fn note_mutable_borrow(&mut self) {
        self.changed_parameters_mut().note_mutable_borrow();
    }

    fn note_call(&mut self, callee: &TypedExpr) {
        self.changed_parameters_mut().note_call(callee);
    }
}

impl<C: FactAccess> ProgramRustTypeLookups for C {
    fn holds_a_rust_type_of_the_program(&self, ty: &Type) -> bool {
        let program_rust_types = &self.collected().checking_facts.program_rust_types;
        program_rust_types.occur_in(ty)
    }
}

impl<C: FactAccess> TypeArguments for C {
    fn fresh_arguments(&mut self, owner: BindingId) -> Vec<Type> {
        let (arities, unifier) = self.arities_beside_unifier();
        arities.fresh_arguments(owner, unifier)
    }
}

impl<C: FactAccess + SubstitutionAccess> Obligations for C {
    fn require_copy(&mut self, value: &Type, origins: BoundOrigins) {
        let copy_trait = self.collected().copy_trait;
        CopyRequirement::new(copy_trait, self.unifier_mut()).require(value, origins);
    }
}

impl<C: FactAccess> CopyTypes for C {
    fn is_copy(&self, ty: &Type) -> bool {
        self.passing_tables().copy_rules().is_copy(ty)
    }
}

impl<C: FactAccess> SmallCopies for C {
    fn is_small_copy(&self, value: &Type) -> bool {
        self.passing_tables().copy_rules().is_small_copy(value)
    }
}

impl<C: FactAccess> CopyValues for C {
    fn holds_copy_value(&self, value: &Type) -> bool {
        self.passing_facts().holds_copy_value(value)
    }
}

impl<C: FactAccess> CopyOnlyUnknowns for C {
    fn allows_only_copy_values(&self, var: TypeVar) -> bool {
        self.passing_facts().allows_only_copy_values(var)
    }
}

impl<C: FactAccess> PlaceReads for C {
    fn read_type(&self, value: &TypedExpr) -> Type {
        self.place_types().read(value)
    }

    fn changed_type(&self, value: &TypedExpr) -> Type {
        self.place_types().changed(value)
    }

    fn field_place(&self, value: &TypedExpr) -> Option<String> {
        self.passing_facts().field_place(value)
    }
}

impl<C: FactAccess + SubstitutionAccess> FieldMoves for C {
    fn moved_base(&mut self, base: TypedExpr) -> TypedExpr {
        if !MovedFieldBase::new(&base, self.unifier()).reads_owned_field() {
            return base;
        }
        let copy_rules = self.passing_tables().copy_rules();
        TypedExpr {
            ty: self.place_types().moved(&base, &copy_rules),
            ..base
        }
    }
}

impl<C: FactAccess + SubstitutionAccess> ExpectedBorrows for C {
    fn fit_borrow(&self, value: TypedExpr, expected: &Type) -> TypedExpr {
        ExpectedBorrow::new(self.passing_tables(), self.unifier()).fit(value, expected)
    }
}

impl<C: FactAccess + SubstitutionAccess> StringViewRules for C {
    fn string_views(&self) -> StringViews<'_> {
        StringViews::new(self.unifier(), self.place_types())
    }
}

impl<C: FactAccess> PlainTypeDisplays for C {
    fn show(&self, ty: &Type) -> String {
        self.passing_tables().display().show(ty)
    }
}

impl<C: FactAccess> PastedTypes for C {
    fn pasted_as_code(&self, ty: &Type) -> PastedType {
        TypePaster::paste_as_code(&self.passing_tables().display(), ty)
    }
}

impl<C: FactAccess + BindingAccess + DeclarationAccess + SubstitutionAccess>
    BorrowedItemsExplanations for C
{
    fn explain_borrowed_items(
        &self,
        site: &ArgumentSite<'_>,
        found: &Type,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        let help = BorrowedItemsHelp::new(BorrowedItemsSources {
            written_parameters: &self.collected().checking_facts.written_parameters,
            bindings: self.bindings(),
            unifier: self.unifier(),
            rust_types: &self.declarations().types().rust_types,
            display: self.passing_tables().display(),
        });
        help.explain(site, found, diagnostic)
    }
}

struct MovedFieldBase<'a> {
    base: &'a TypedExpr,
    unifier: &'a Unifier,
}

impl<'a> MovedFieldBase<'a> {
    fn new(base: &'a TypedExpr, unifier: &'a Unifier) -> Self {
        Self { base, unifier }
    }

    fn reads_owned_field(&self) -> bool {
        self.base.field_place().is_some_and(|place| {
            place.reads_field()
                && !matches!(
                    self.unifier.shallow(place.root_type),
                    Type::Ref(..) | Type::Mut(..)
                )
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::core::PrimitiveType;
    use crate::types::Type;
    use crate::types::collected_program_fixture::CollectedProgramFixture;
    use crate::types::forms::SmallCopies;

    #[test]
    fn a_string_is_no_small_copy() {
        let mut fixture = CollectedProgramFixture::new("(defn main ())");
        let session = fixture.checker().session();
        assert!(session.is_small_copy(&Type::bool()));
        assert!(!session.is_small_copy(&Type::Primitive(PrimitiveType::String)));
    }
}
