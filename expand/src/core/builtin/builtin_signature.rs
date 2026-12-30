use std::iter;

use super::Builtin;
use crate::core::PrimitiveType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltinSignature {
    parameters: &'static [PrimitiveType],
    further: FurtherArguments,
    result: PrimitiveType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FurtherArguments {
    None,
    UpTo(usize),
    Any,
}

impl BuiltinSignature {
    const FORM: PrimitiveType = PrimitiveType::Form;
    const BOOL: PrimitiveType = PrimitiveType::Bool;
    const UNIT: PrimitiveType = PrimitiveType::Unit;
    const NEVER: PrimitiveType = PrimitiveType::Never;

    pub fn of(builtin: Builtin) -> Self {
        match builtin {
            Builtin::CurrentModule
            | Builtin::LanguageName
            | Builtin::ProgramModules
            | Builtin::ProjectFileName
            | Builtin::ProjectModules => Self::new(&[], Self::FORM),
            Builtin::List | Builtin::Concat | Builtin::MakeString => {
                Self::new(&[], Self::FORM).taking(FurtherArguments::Any)
            }
            Builtin::MakeSymbol | Builtin::DefinitionSymbol | Builtin::TypeDefinitionSymbol => {
                Self::new(&[Self::FORM], Self::FORM).taking(FurtherArguments::Any)
            }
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
            | Builtin::Located => Self::new(&[Self::FORM; 2], Self::FORM),
            Builtin::ReadForm => Self::new(&[Self::FORM; 3], Self::FORM),
            Builtin::IsEmpty
            | Builtin::IsSymbol
            | Builtin::IsKeyword
            | Builtin::IsList
            | Builtin::IsString
            | Builtin::IsNumber
            | Builtin::IsPatternHead
            | Builtin::SetMacroStepLimit => Self::new(&[Self::FORM], Self::BOOL),
            Builtin::SameBinding
            | Builtin::NumberLt
            | Builtin::NumberLe
            | Builtin::NumberGt
            | Builtin::NumberGe
            | Builtin::ValueEq
            | Builtin::StringContains => Self::new(&[Self::FORM; 2], Self::BOOL),
            Builtin::BoolNot => Self::new(&[Self::BOOL], Self::BOOL),
            Builtin::DeclareDefinition
            | Builtin::DeclareTypeDefinition
            | Builtin::DeclareMacroDefinition => Self::new(&[Self::FORM], Self::UNIT),
            Builtin::AddModuleNote => Self::new(&[Self::FORM; 2], Self::UNIT),
            Builtin::Warn => {
                Self::new(&[Self::FORM; 3], Self::UNIT).taking(FurtherArguments::UpTo(1))
            }
            Builtin::Fail => {
                Self::new(&[Self::FORM; 2], Self::NEVER).taking(FurtherArguments::UpTo(2))
            }
            Builtin::First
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
            | Builtin::IntroducingMacro => Self::new(&[Self::FORM], Self::FORM),
        }
    }

    const fn new(parameters: &'static [PrimitiveType], result: PrimitiveType) -> Self {
        Self {
            parameters,
            further: FurtherArguments::None,
            result,
        }
    }

    const fn taking(self, further: FurtherArguments) -> Self {
        Self { further, ..self }
    }

    pub fn result(&self) -> PrimitiveType {
        self.result
    }

    pub fn parameters_for(
        &self,
        argument_count: usize,
    ) -> impl Iterator<Item = PrimitiveType> + use<> {
        let further = argument_count.saturating_sub(self.parameters.len());
        let further = match self.further {
            FurtherArguments::None => 0,
            FurtherArguments::UpTo(most) => further.min(most),
            FurtherArguments::Any => further,
        };
        (self.parameters.iter().copied()).chain(iter::repeat_n(Self::FORM, further))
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
