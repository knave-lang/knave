use std::iter;

use super::Builtin;
use crate::core::PrimitiveType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltinSignature {
    parameters: &'static [PrimitiveType],
    most_arguments: usize,
    result: PrimitiveType,
}

impl BuiltinSignature {
    const FORM: PrimitiveType = PrimitiveType::Form;
    const BOOL: PrimitiveType = PrimitiveType::Bool;
    const UNIT: PrimitiveType = PrimitiveType::Unit;
    const NEVER: PrimitiveType = PrimitiveType::Never;

    const NO_LIMIT: usize = usize::MAX;
    const ALL: &'static [Self; Builtin::NAMES.len()] = &Self::in_position_order();

    pub fn of(builtin: Builtin) -> &'static Self {
        &Self::ALL[builtin.position()]
    }

    const fn in_position_order() -> [Self; Builtin::NAMES.len()] {
        let mut signatures = [Self::stated_for(Builtin::First); Builtin::NAMES.len()];
        let mut position = 0;
        while position < signatures.len() {
            let (builtin, _) = Builtin::NAMES[position];
            signatures[position] = Self::stated_for(builtin);
            position += 1;
        }
        signatures
    }

    const fn stated_for(builtin: Builtin) -> Self {
        let parameters = Self::required_parameters(builtin);
        Self {
            parameters,
            most_arguments: Self::most_arguments(builtin, parameters.len()),
            result: Self::result_of(builtin),
        }
    }

    const fn most_arguments(builtin: Builtin, required: usize) -> usize {
        match builtin {
            Builtin::List
            | Builtin::Concat
            | Builtin::MakeString
            | Builtin::MakeSymbol
            | Builtin::DefinitionSymbol
            | Builtin::TypeDefinitionSymbol => Self::NO_LIMIT,
            Builtin::Warn => required + 1,
            Builtin::Fail => required + 2,
            _ => required,
        }
    }

    const fn required_parameters(builtin: Builtin) -> &'static [PrimitiveType] {
        match builtin {
            Builtin::CurrentModule
            | Builtin::LanguageName
            | Builtin::ProgramModules
            | Builtin::ProjectFileName
            | Builtin::ProjectModules
            | Builtin::List
            | Builtin::Concat
            | Builtin::MakeString => &[],
            Builtin::BoolNot => &[Self::BOOL],
            Builtin::MakeSymbol
            | Builtin::DefinitionSymbol
            | Builtin::TypeDefinitionSymbol
            | Builtin::IsEmpty
            | Builtin::IsSymbol
            | Builtin::IsKeyword
            | Builtin::IsList
            | Builtin::IsString
            | Builtin::IsNumber
            | Builtin::IsPatternHead
            | Builtin::SetMacroStepLimit
            | Builtin::DeclareDefinition
            | Builtin::DeclareTypeDefinition
            | Builtin::DeclareMacroDefinition
            | Builtin::First
            | Builtin::Rest
            | Builtin::Len
            | Builtin::SymbolName
            | Builtin::KeywordName
            | Builtin::KeywordField
            | Builtin::FieldKeyword
            | Builtin::KeywordTrimEnd
            | Builtin::DefinitionCall
            | Builtin::TypeDefinitionCall
            | Builtin::ExpandCall
            | Builtin::SortedNames
            | Builtin::DistinctLeadingLines
            | Builtin::EscapeString
            | Builtin::EscapeChar
            | Builtin::EscapeFormat
            | Builtin::StringLines
            | Builtin::StringTrimStart
            | Builtin::StringTrimEnd
            | Builtin::StringLength
            | Builtin::StringLowercase
            | Builtin::FormLocation
            | Builtin::ProjectFolders
            | Builtin::ModuleExports
            | Builtin::ModuleDefinitions
            | Builtin::ModuleSymbol
            | Builtin::RequireModule
            | Builtin::IntroducingMacro => &[Self::FORM],
            Builtin::Prepend
            | Builtin::Nth
            | Builtin::Take
            | Builtin::Drop
            | Builtin::ClosestName
            | Builtin::NumberAdd
            | Builtin::NumberSub
            | Builtin::StringStripSuffix
            | Builtin::StringStripPrefix
            | Builtin::StringDrop
            | Builtin::ModuleNotes
            | Builtin::PinnedAt
            | Builtin::Located
            | Builtin::SameBinding
            | Builtin::NumberLt
            | Builtin::NumberLe
            | Builtin::NumberGt
            | Builtin::NumberGe
            | Builtin::ValueEq
            | Builtin::StringContains
            | Builtin::AddModuleNote
            | Builtin::Fail => &[Self::FORM; 2],
            Builtin::ReadForm | Builtin::Warn => &[Self::FORM; 3],
        }
    }

    const fn result_of(builtin: Builtin) -> PrimitiveType {
        match builtin {
            Builtin::IsEmpty
            | Builtin::IsSymbol
            | Builtin::IsKeyword
            | Builtin::IsList
            | Builtin::IsString
            | Builtin::IsNumber
            | Builtin::IsPatternHead
            | Builtin::SetMacroStepLimit
            | Builtin::SameBinding
            | Builtin::NumberLt
            | Builtin::NumberLe
            | Builtin::NumberGt
            | Builtin::NumberGe
            | Builtin::ValueEq
            | Builtin::StringContains
            | Builtin::BoolNot => Self::BOOL,
            Builtin::DeclareDefinition
            | Builtin::DeclareTypeDefinition
            | Builtin::DeclareMacroDefinition
            | Builtin::AddModuleNote
            | Builtin::Warn => Self::UNIT,
            Builtin::Fail => Self::NEVER,
            Builtin::First
            | Builtin::Rest
            | Builtin::List
            | Builtin::Prepend
            | Builtin::Concat
            | Builtin::Len
            | Builtin::Nth
            | Builtin::Take
            | Builtin::Drop
            | Builtin::SymbolName
            | Builtin::KeywordName
            | Builtin::KeywordField
            | Builtin::FieldKeyword
            | Builtin::KeywordTrimEnd
            | Builtin::MakeSymbol
            | Builtin::MakeString
            | Builtin::DefinitionSymbol
            | Builtin::TypeDefinitionSymbol
            | Builtin::DefinitionCall
            | Builtin::TypeDefinitionCall
            | Builtin::ExpandCall
            | Builtin::ClosestName
            | Builtin::SortedNames
            | Builtin::DistinctLeadingLines
            | Builtin::NumberAdd
            | Builtin::NumberSub
            | Builtin::EscapeString
            | Builtin::EscapeChar
            | Builtin::EscapeFormat
            | Builtin::StringStripSuffix
            | Builtin::StringStripPrefix
            | Builtin::StringLines
            | Builtin::StringTrimStart
            | Builtin::StringTrimEnd
            | Builtin::StringLength
            | Builtin::StringDrop
            | Builtin::StringLowercase
            | Builtin::ModuleNotes
            | Builtin::FormLocation
            | Builtin::ProjectFolders
            | Builtin::PinnedAt
            | Builtin::ProgramModules
            | Builtin::ModuleExports
            | Builtin::ModuleDefinitions
            | Builtin::CurrentModule
            | Builtin::ModuleSymbol
            | Builtin::RequireModule
            | Builtin::ProjectFileName
            | Builtin::LanguageName
            | Builtin::ReadForm
            | Builtin::Located
            | Builtin::ProjectModules
            | Builtin::IntroducingMacro => Self::FORM,
        }
    }

    pub fn result(&self) -> PrimitiveType {
        self.result
    }

    pub fn parameters_for(
        &self,
        argument_count: usize,
    ) -> impl Iterator<Item = PrimitiveType> + use<> {
        let further = self.closest_accepted_count(argument_count) - self.parameters.len();
        (self.parameters.iter().copied()).chain(iter::repeat_n(Self::FORM, further))
    }

    pub fn closest_accepted_count(&self, argument_count: usize) -> usize {
        argument_count.clamp(self.parameters.len(), self.most_arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::BuiltinSignature;
    use crate::core::{Builtin, PrimitiveType};

    struct SignatureFixture;

    impl SignatureFixture {
        const MANY_ARGUMENTS: usize = 9;

        fn argument_counts(builtin: Builtin) -> (usize, usize) {
            let signature = BuiltinSignature::of(builtin);
            let taken = |given| signature.parameters_for(given).count();
            (taken(0), taken(Self::MANY_ARGUMENTS))
        }

        fn result(builtin: Builtin) -> PrimitiveType {
            BuiltinSignature::of(builtin).result()
        }
    }

    #[test]
    fn each_builtin_finds_its_own_signature_row() {
        for builtin in Builtin::all() {
            let stated = BuiltinSignature::stated_for(builtin);
            assert_eq!(*BuiltinSignature::of(builtin), stated);
        }
    }

    #[test]
    fn a_fixed_signature_ignores_the_argument_count() {
        assert_eq!(SignatureFixture::argument_counts(Builtin::First), (1, 1));
        assert_eq!(SignatureFixture::argument_counts(Builtin::Nth), (2, 2));
        assert_eq!(SignatureFixture::argument_counts(Builtin::ReadForm), (3, 3));
    }

    #[test]
    fn an_optional_argument_extends_a_signature_to_its_limit() {
        assert_eq!(SignatureFixture::argument_counts(Builtin::Warn), (3, 4));
        assert_eq!(SignatureFixture::argument_counts(Builtin::Fail), (2, 4));
    }

    #[test]
    fn a_variadic_signature_takes_every_argument() {
        let many = SignatureFixture::MANY_ARGUMENTS;
        assert_eq!(SignatureFixture::argument_counts(Builtin::List), (0, many));
        assert_eq!(
            SignatureFixture::argument_counts(Builtin::MakeSymbol),
            (1, many)
        );
    }

    #[test]
    fn the_closest_accepted_count_stays_within_the_limits_of_a_signature() {
        let closest = |builtin, given| BuiltinSignature::of(builtin).closest_accepted_count(given);
        assert_eq!([0, 2, 9].map(|given| closest(Builtin::Nth, given)), [2; 3]);
        assert_eq!(
            [0, 3, 9].map(|given| closest(Builtin::Fail, given)),
            [2, 3, 4]
        );
        assert_eq!(
            [0, 1, 9].map(|given| closest(Builtin::MakeSymbol, given)),
            [1, 1, 9]
        );
    }

    #[test]
    fn a_signature_states_what_its_builtin_returns() {
        assert_eq!(
            SignatureFixture::result(Builtin::First),
            PrimitiveType::Form
        );
        assert_eq!(
            SignatureFixture::result(Builtin::ValueEq),
            PrimitiveType::Bool
        );
        assert_eq!(SignatureFixture::result(Builtin::Warn), PrimitiveType::Unit);
        assert_eq!(
            SignatureFixture::result(Builtin::Fail),
            PrimitiveType::Never
        );
    }

    #[test]
    fn negation_takes_a_boolean_and_every_other_builtin_takes_forms() {
        for builtin in Builtin::all() {
            let expected = match builtin {
                Builtin::BoolNot => PrimitiveType::Bool,
                _ => PrimitiveType::Form,
            };
            let mut parameters = BuiltinSignature::of(builtin).parameters_for(1);
            assert!(parameters.all(|parameter| parameter == expected));
        }
    }
}
