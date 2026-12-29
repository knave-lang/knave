use super::argument_temporaries::ArgumentTemporaries;
use super::piece_filling::PieceFilling;
use super::slot::Slot;
use super::written_pieces::WrittenPieces;
use crate::core::Piece;
use crate::emit::fragment::{Code, Precedence};
use crate::emit::operator::RustText;
use crate::emit::substitution::Substitution;
use crate::emit::template::Template;
use crate::emit::template_arguments::TemplateArguments;
use crate::emit::template_error::TemplateError;
use crate::emit::type_arguments::TypeArguments;

pub(in crate::emit) struct FilledTemplate<'t> {
    template: &'t Template,
    types: &'t TypeArguments<'t>,
    places: &'t [bool],
}

impl<'t> FilledTemplate<'t> {
    const UNARY_OPERATORS: [char; 4] = ['-', '!', '*', '&'];

    pub(in crate::emit) fn new(
        template: &'t Template,
        types: &'t TypeArguments<'t>,
        places: &'t [bool],
    ) -> Self {
        Self {
            template,
            types,
            places,
        }
    }

    pub(in crate::emit) fn code(
        &self,
        arguments: TemplateArguments,
    ) -> Result<Code, TemplateError> {
        if let Some(missing) = self.placeholder_past(arguments.len()) {
            return Err(TemplateError::MissingArgument(missing.clone()));
        }
        match self.bound_in_order(arguments).into_substitution() {
            Substitution::Inline(codes) => self.inline(codes),
            Substitution::Bind(bound) => ArgumentTemporaries::binding(bound)
                .block_around(|names| self.substitute(names, &[])),
        }
    }

    fn placeholder_past(&self, arguments: usize) -> Option<&'t Piece> {
        self.pieces()
            .iter()
            .find(|piece| matches!(piece, Piece::Placeholder { index, .. } if *index >= arguments))
    }

    fn bound_in_order(&self, arguments: TemplateArguments) -> TemplateArguments {
        if self.template.binds_arguments(self.places) {
            arguments.bound()
        } else {
            arguments
        }
    }

    fn inline(&self, mut arguments: Vec<Code>) -> Result<Code, TemplateError> {
        match self.pieces() {
            [
                Piece::Placeholder {
                    index,
                    conversion: None,
                    ..
                },
            ] => Ok(arguments.swap_remove(*index)),
            [placeholder @ Piece::TypeNamePlaceholder { name }] => {
                PieceFilling::known_type(self.types.shown_name(name), placeholder)
            }
            _ => self.substitute(&arguments, self.places),
        }
    }

    fn substitute(&self, arguments: &[Code], places: &[bool]) -> Result<Code, TemplateError> {
        let filling = PieceFilling::new(arguments, self.types);
        let written = WrittenPieces::naming_places(self.pieces(), places);
        let mut fragments = Vec::new();
        let mut bare_struct_literal = false;
        for (position, piece) in written.iter().enumerate() {
            let filled = filling.code(piece, &Slot::new(self.pieces(), position))?;
            bare_struct_literal |=
                filled.bare_struct_literal && written.is_outside_delimiters(position);
            fragments.extend(filled.fragments);
        }
        Ok(Code {
            fragments,
            precedence: self.precedence(),
            bare_struct_literal,
        })
    }

    fn pieces(&self) -> &'t [Piece] {
        self.template.parsed.pieces()
    }

    fn precedence(&self) -> Precedence {
        let text = self.template.parsed.text().trim();
        if RustText::new(text).has_top_level_operator() {
            Precedence::Operator
        } else if text.starts_with(Self::UNARY_OPERATORS) {
            Precedence::Prefix
        } else {
            Precedence::Atom
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::FilledTemplate;
    use crate::core::{BindingArena, Piece};
    use crate::emit::fragment::{Code, Fragment, Precedence};
    use crate::emit::preceded_code::PrecededCode;
    use crate::emit::template::Template;
    use crate::emit::template::type_names::TypeNames;
    use crate::emit::template_arguments::TemplateArguments;
    use crate::emit::template_error::TemplateError;
    use crate::emit::type_arguments::TypeArguments;
    use crate::types::{GenericId, Type, TypeDisplay};

    struct Filling;

    impl Filling {
        fn text(template: &str, arguments: Vec<Code>) -> String {
            Self::code(template, arguments).text()
        }

        fn code(template: &str, arguments: Vec<Code>) -> Code {
            Self::filled(template, TemplateArguments::Written(arguments))
                .expect("a filled template")
        }

        fn error(template: &str, arguments: Vec<Code>) -> TemplateError {
            Self::filled(template, TemplateArguments::Written(arguments))
                .expect_err("an unfilled template")
        }

        fn filled(template: &str, arguments: TemplateArguments) -> Result<Code, TemplateError> {
            FilledTemplate::new(&Template::new(template), &TypeArguments::default(), &[])
                .code(arguments)
        }

        fn text_naming_places(template: &str, places: &[bool]) -> String {
            let arguments = places.iter().map(|_| Code::atom("x")).collect();
            FilledTemplate::new(&Template::new(template), &TypeArguments::default(), places)
                .code(TemplateArguments::Written(arguments))
                .expect("a filled template")
                .text()
        }

        fn text_with_item_type(template: &str) -> String {
            let (bindings, generics) = (BindingArena::default(), FxHashMap::default());
            let names = TypeNames::new(TypeDisplay::new(&bindings, &generics));
            let item = Type::Generic(GenericId::new(0));
            let types = TypeArguments::new(vec![("item".to_string(), item)], names, |_| {
                "Item".to_string()
            });
            FilledTemplate::new(&Template::new(template), &types, &[])
                .code(TemplateArguments::Written(vec![Code::atom("x")]))
                .expect("a known type")
                .text()
        }

        fn operator(text: &str) -> Code {
            Code::with(text, Precedence::Operator)
        }
    }

    #[test]
    fn substitutes_placeholders_and_braces() {
        assert_eq!(
            Filling::text("println!(\"{{}}\", {0})", vec![Code::atom("x")]),
            "println!(\"{}\", x)"
        );
    }

    #[test]
    fn keeps_a_template_that_is_one_placeholder() {
        let sum = Filling::operator("a + b");
        assert_eq!(Filling::text("{0}", vec![sum]), "a + b");
    }

    #[test]
    fn converts_an_owned_binding_into_an_iterator() {
        assert_eq!(
            Filling::text(
                "{owned 0}.any({1})",
                vec![Code::atom("values"), Code::atom("big")]
            ),
            "values.into_iter().any(big)"
        );
    }

    #[test]
    fn passes_an_owned_temporary_as_written() {
        assert_eq!(
            Filling::text(
                "{owned 0}.any({1})",
                vec![Code::atom("years.iter()"), Code::atom("big")]
            ),
            "years.iter().any(big)"
        );
    }

    #[test]
    fn converts_an_index_in_its_place() {
        assert_eq!(
            Filling::text(
                "&{0}[{index 1}]",
                vec![Code::atom("items"), Code::atom("i")]
            ),
            "&items[crate::rt::index(i)]"
        );
    }

    #[test]
    fn converts_a_template_that_is_one_converted_placeholder() {
        assert_eq!(
            Filling::text("{index 0}", vec![Code::atom("i")]),
            "crate::rt::index(i)"
        );
    }

    #[test]
    fn writes_a_converted_operation_without_parentheses() {
        assert_eq!(
            Filling::text(
                "{0}.get({index? 1})",
                vec![Code::atom("items"), Filling::operator("i + 1")]
            ),
            "items.get(usize::try_from(i + 1).unwrap_or(usize::MAX))"
        );
    }

    #[test]
    fn a_template_binds_as_tightly_as_its_outermost_operator() {
        for (template, precedence) in [
            ("*{0} = {1}", Precedence::Operator),
            ("*{0}", Precedence::Prefix),
            ("f({0}, {1})", Precedence::Atom),
        ] {
            let code = Filling::code(template, vec![Code::atom("x"), Code::atom("y")]);
            assert_eq!(code.precedence, precedence, "{template}");
        }
    }

    #[test]
    fn a_struct_literal_is_bare_only_outside_delimiters() {
        for (template, bare) in [("{0} == {1}", true), ("f({0}, {1})", false)] {
            let point = Code::struct_literal(vec![Code::atom("Point {}")]);
            let code = Filling::code(template, vec![Code::atom("x"), point]);
            assert_eq!(code.bare_struct_literal, bare, "{template}");
        }
    }

    #[test]
    fn names_a_place_without_its_dereference() {
        for (template, places, text) in [
            ("*{0} = {1}", [true, false], "x = x"),
            ("*{0} = {1}", [false, false], "*x = x"),
            ("{0} = *{1}", [true, false], "x = *x"),
            ("f({0}, {1})", [false, true], "f(x, x)"),
        ] {
            assert_eq!(Filling::text_naming_places(template, &places), text);
        }
    }

    #[test]
    fn parenthesizes_a_dereference_before_a_spaced_method_call() {
        let dereference = Code::with("*r", Precedence::Prefix);
        assert_eq!(
            Filling::text("{0} .trim()", vec![dereference]),
            "(*r) .trim()"
        );
    }

    #[test]
    fn keeps_a_dereference_beside_an_operator() {
        let dereference = Code::with("*r", Precedence::Prefix);
        assert_eq!(
            Filling::text("{0} + {1}", vec![dereference, Code::atom("x")]),
            "*r + x"
        );
    }

    #[test]
    fn parenthesizes_operator_arguments_before_a_method() {
        assert_eq!(
            Filling::text("{0}.sqrt()", vec![Filling::operator("a - b")]),
            "(a - b).sqrt()"
        );
    }

    #[test]
    fn leaves_isolated_arguments_alone() {
        assert_eq!(
            Filling::text(
                "f({0}, {1})",
                vec![Filling::operator("a + b"), Filling::operator("c * d")]
            ),
            "f(a + b, c * d)"
        );
    }

    #[test]
    fn parenthesizes_an_operand_by_its_side_of_the_operator() {
        let difference = || Filling::operator("a - b");
        assert_eq!(
            Filling::text("{0} - {1}", vec![difference(), difference()]),
            "a - b - (a - b)"
        );
    }

    #[test]
    fn parenthesizes_every_operand_beside_two_operators() {
        let product = Filling::operator("a * b");
        assert_eq!(
            Filling::text(
                "{0} + {1} + {2}",
                vec![product, Code::atom("x"), Code::atom("y")]
            ),
            "(a * b) + x + y"
        );
    }

    #[test]
    fn substitutes_a_named_type_placeholder() {
        assert_eq!(
            Filling::text_with_item_type("{0}.parse::<{item}>()"),
            "x.parse::<Item>()"
        );
    }

    #[test]
    fn parenthesizes_a_type_name_only_beside_an_operator() {
        let name = Filling::text_with_item_type("{name item}");
        assert_eq!(
            Filling::text_with_item_type("{name item} == {0}"),
            format!("({name}) == x")
        );
        assert_eq!(
            Filling::text_with_item_type("f({0}, {name item})"),
            format!("f(x, {name})")
        );
    }

    #[test]
    fn keeps_a_template_that_is_one_type_name() {
        let name = Filling::text_with_item_type("{name item}");
        assert!(
            name.starts_with("match std::any::type_name::<Item>()"),
            "{name}"
        );
    }

    #[test]
    fn reports_a_missing_argument() {
        let second = Template::new("{1}").parsed.pieces()[0].clone();
        assert_eq!(
            Filling::error("{0} + {1}", vec![Code::atom("x")]),
            TemplateError::MissingArgument(second)
        );
    }

    #[test]
    fn a_format_placeholder_needs_the_format_of_its_argument() {
        assert_eq!(
            Filling::error("println!(\"{format 0}\", {0})", vec![Code::atom("x")]),
            TemplateError::MissingArgument(Piece::FormatPlaceholder { index: 0 })
        );
    }

    #[test]
    fn reports_a_missing_type_argument() {
        assert_eq!(
            Filling::error("{target}", Vec::new()),
            TemplateError::MissingTypeArgument(Piece::TypePlaceholder {
                name: "target".to_string()
            })
        );
    }

    #[test]
    fn reports_a_missing_type_name() {
        for template in ["{name target}", "f({name target})"] {
            assert_eq!(
                Filling::error(template, Vec::new()),
                TemplateError::MissingTypeArgument(Piece::TypeNamePlaceholder {
                    name: "target".to_string()
                }),
                "{template}"
            );
        }
    }

    #[test]
    fn reports_an_unresolved_binder() {
        assert_eq!(
            Filling::error("|{!left}| {!left}", Vec::new()),
            TemplateError::UnresolvedBinder(Piece::BinderPlaceholder {
                name: "left".to_string()
            })
        );
    }

    #[test]
    fn binds_repeated_complex_arguments_to_temporaries() {
        let code = Filling::code("{0} * {0}", vec![Code::atom("next()")]);
        assert_eq!(code.precedence, Precedence::Block);
        assert!(code.text().contains("let template_argument_0 = next();"));
    }

    #[test]
    fn binds_every_argument_when_one_needs_a_binding() {
        let arguments = vec![Code::atom("x"), Code::atom("next()")];
        let text = Filling::text("{1} + {0} + {0}", arguments);
        assert!(text.contains("let template_argument_0 = x;"));
        assert!(text.contains("let template_argument_1 = next();"));
    }

    #[test]
    fn runs_the_statements_of_an_argument_before_its_binding() {
        let statements = vec![Fragment::Text("let owner = make();".to_string())];
        let argument = PrecededCode::new(statements, Code::atom("owner.get()"));
        let text = Filling::filled("{0} * {0}", TemplateArguments::Bound(vec![argument]))
            .expect("a filled template")
            .text();
        let owner = text.find("let owner = make();").expect("the statement");
        let binding = text
            .find("let template_argument_0 = owner.get();")
            .expect("the binding");
        assert!(owner < binding);
    }
}
