use std::cell::OnceCell;
use std::rc::Rc;

use self::inlined_call::InlinedCall;
use super::argument_role::ArgumentRole;
use super::borrowed_array::BorrowedArray;
use super::converted_argument::ConvertedArgument;
use super::format_arguments::FormatArguments;
use super::fragment::{Code, Fragment, Precedence};
use super::operator::{RustOperator, RustText, Side};
use super::preceded_code::PrecededCode;
use super::substitution::Substitution;
use super::template_arguments::TemplateArguments;
use super::template_error::TemplateError;
use super::type_arguments::TypeArguments;
use crate::core::{Access, AutoborrowedReceiver, Conversion, ParsedTemplate, Piece, PieceLiterals};

pub(super) mod call_layout;
mod inlined_call;
pub(super) mod judged_templates;
pub(super) mod known_call_layouts;
pub(super) mod plan_templates;
pub(super) mod type_names;

pub struct Template {
    parsed: ParsedTemplate,
    formatted: OnceCell<Rc<[usize]>>,
}

impl Template {
    const TEMPORARY_PREFIX: &str = "template_argument_";
    const UNARY_OPERATORS: [char; 4] = ['-', '!', '*', '&'];
    const POSTFIX_OPERATORS: [char; 4] = ['.', '[', '(', '?'];
    const SEPARATORS_BEFORE: [char; 3] = ['(', ',', '['];

    pub fn new(text: &str) -> Self {
        Self {
            parsed: ParsedTemplate::parse(text).expect("the expansion stage checked the template"),
            formatted: OnceCell::new(),
        }
    }

    pub fn is_path(&self) -> bool {
        self.parsed.is_path()
    }

    pub fn borrows(&self, argument: usize) -> bool {
        self.parsed.borrows(argument)
    }

    pub fn dereferences(&self, argument: usize) -> bool {
        self.parsed.dereferences(argument)
    }

    pub(super) fn written_role(&self, argument: usize) -> Option<ArgumentRole> {
        let formatted = self.formatted.get_or_init(|| {
            FormatArguments::new(self.parsed.pieces())
                .formatted()
                .into()
        });
        if formatted.contains(&argument) {
            let role = if self.parsed.borrows(argument) {
                ArgumentRole::Formatted
            } else {
                ArgumentRole::Coerced
            };
            return Some(role);
        }
        if !AutoborrowedReceiver::of(&self.parsed).is(argument) {
            return None;
        }
        let position = self
            .parsed
            .pieces()
            .iter()
            .position(|piece| piece.is_placeholder_of(argument))?;
        self.literal_at(position + 1).map(ArgumentRole::receiving)
    }

    pub fn is_binary_operation(&self) -> bool {
        self.binary_operator().is_some()
    }

    pub fn indexes(&self, argument: usize) -> bool {
        self.parsed.indexes(argument)
    }

    #[cfg(test)]
    pub fn text(&self) -> &str {
        self.parsed.text()
    }

    pub fn binder_names(&self) -> Vec<&str> {
        self.parsed.binder_names()
    }

    pub fn with_literals(self, literals: &impl PieceLiterals) -> Self {
        if !self
            .parsed
            .pieces()
            .iter()
            .any(|piece| literals.literal(piece).is_some())
        {
            return self;
        }
        Self {
            parsed: self.parsed.with_literals(literals),
            formatted: OnceCell::new(),
        }
    }

    pub fn without_inlined_calls(
        &self,
        arguments: usize,
        mut inlines: impl FnMut(usize, &[&str]) -> bool,
    ) -> InlinedCalls<'_> {
        let mut rewritten: Option<Self> = None;
        let mut calls = Vec::new();
        for position in 0..arguments {
            let template = rewritten.as_ref().unwrap_or(self);
            let Some(call_arguments) = template.parsed.called_arguments(position) else {
                continue;
            };
            if !inlines(position, &call_arguments) {
                continue;
            }
            let Some(without) = template.without_call(position) else {
                continue;
            };
            calls.push(InlinedCall::new(position, &call_arguments));
            rewritten = Some(without);
        }
        InlinedCalls::new(self, rewritten, calls)
    }

    fn without_call(&self, argument: usize) -> Option<Self> {
        let text = self.parsed.text();
        let token = [format!("{{{argument}}}"), format!("{{&{argument}}}")]
            .into_iter()
            .find_map(|token| text.find(&token).map(|offset| (offset, token.len())))?;
        let call = &text[token.0 + token.1..];
        let trimmed = call.trim_start();
        if !trimmed.starts_with('(') {
            return None;
        }
        let open = call.len() - trimmed.len();
        let close = call[open..].find(')')? + open;
        let mut without = text.to_string();
        without.replace_range(token.0 + token.1 + open..token.0 + token.1 + close + 1, "");
        Some(Self::new(&without))
    }

    pub fn inline_with_types(
        &self,
        arguments: TemplateArguments,
        types: &TypeArguments<'_>,
        places: &[bool],
    ) -> Result<Code, TemplateError> {
        if let Some(missing) = self.parsed.pieces().iter().find(
            |piece| matches!(piece, Piece::Placeholder { index, .. } if *index >= arguments.len()),
        ) {
            return Err(TemplateError::MissingArgument(missing.clone()));
        }
        let arguments = if self.binds_arguments(places) {
            arguments.bound()
        } else {
            arguments
        };
        let mut arguments = match arguments.into_substitution() {
            Substitution::Inline(codes) => codes,
            Substitution::Bind(bound) => return self.inline_with_temporaries(bound, types),
        };
        if let [
            Piece::Placeholder {
                index,
                conversion: None,
                ..
            },
        ] = self.parsed.pieces()
        {
            return Ok(arguments.swap_remove(*index));
        }
        if let [placeholder @ Piece::TypeNamePlaceholder { name }] = self.parsed.pieces() {
            return PieceFilling::known_type(types.shown_name(name), placeholder);
        }
        self.substitute(&arguments, types, places)
    }

    fn substitute(
        &self,
        arguments: &[Code],
        types: &TypeArguments<'_>,
        places: &[bool],
    ) -> Result<Code, TemplateError> {
        let filling = PieceFilling {
            template: self,
            arguments,
            types,
        };
        let pieces = self.pieces_without_deref(places);
        let mut fragments = Vec::new();
        let mut bare_struct_literal = false;
        for (position, piece) in pieces.iter().enumerate() {
            let filled = filling.code(piece, position)?;
            bare_struct_literal |=
                filled.bare_struct_literal && Self::is_outside_delimiters(&pieces[..position]);
            fragments.extend(filled.fragments);
        }
        Ok(Code {
            fragments,
            precedence: self.precedence(),
            bare_struct_literal,
        })
    }

    fn is_outside_delimiters(preceding: &[Piece]) -> bool {
        let text: String = preceding
            .iter()
            .filter_map(|piece| match piece {
                Piece::Literal(literal) => Some(literal.as_str()),
                Piece::Placeholder { .. }
                | Piece::TypePlaceholder { .. }
                | Piece::TypeNamePlaceholder { .. }
                | Piece::BinderPlaceholder { .. }
                | Piece::FormatPlaceholder { .. } => None,
            })
            .collect();
        RustText::new(&text).closes_every_delimiter()
    }

    fn pieces_without_deref(&self, places: &[bool]) -> Vec<Piece> {
        let mut pieces = self.parsed.pieces().to_vec();
        for position in 0..pieces.len() {
            let Piece::Placeholder { index, .. } = &pieces[position] else {
                continue;
            };
            if !places.get(*index).copied().unwrap_or(false) {
                continue;
            }
            if let Some(Piece::Literal(literal)) = position
                .checked_sub(1)
                .and_then(|previous| pieces.get_mut(previous))
                && literal.ends_with('*')
            {
                literal.pop();
            }
        }
        pieces
    }

    fn keeps_whole(&self, argument: &Code, position: usize) -> bool {
        argument.is_atomic() || self.is_isolated(position) || self.holds_prefix(argument, position)
    }

    fn keeps_operator(&self, argument: &Code, position: usize) -> bool {
        let Some((operator, operator_position)) = self.binary_operator() else {
            return false;
        };
        let Some(inner) = RustOperator::outermost(&argument.text()) else {
            return false;
        };
        !inner.needs_parentheses(operator, Self::side(position, operator_position))
    }

    fn side(position: usize, operator_position: usize) -> Side {
        if position < operator_position {
            Side::Left
        } else {
            Side::Right
        }
    }

    fn binary_operator(&self) -> Option<(RustOperator, usize)> {
        let mut found = None;
        for (position, piece) in self.parsed.pieces().iter().enumerate() {
            let Piece::Literal(literal) = piece else {
                continue;
            };
            for token in RustText::new(literal).tokens() {
                let Some(operator) = RustOperator::at(token) else {
                    continue;
                };
                if !self.binary_operands(position) {
                    continue;
                }
                if found.is_some() {
                    return None;
                }
                found = Some((operator, position));
            }
        }
        found
    }

    fn binary_operands(&self, operator_position: usize) -> bool {
        let has_left = self.parsed.pieces()[..operator_position]
            .iter()
            .any(Self::is_operand);
        let has_right = self.parsed.pieces()[operator_position + 1..]
            .iter()
            .any(Self::is_operand);
        has_left && has_right
    }

    fn is_operand(piece: &Piece) -> bool {
        match piece {
            Piece::Placeholder { .. }
            | Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. }
            | Piece::FormatPlaceholder { .. } => true,
            Piece::Literal(literal) => !literal.trim().is_empty(),
        }
    }

    fn holds_prefix(&self, argument: &Code, position: usize) -> bool {
        let followed_by_postfix = self
            .literal_at(position + 1)
            .is_some_and(|text| text.trim_start().starts_with(Self::POSTFIX_OPERATORS));
        argument.precedence == Precedence::Prefix && !followed_by_postfix
    }

    fn is_isolated(&self, position: usize) -> bool {
        let before = position
            .checked_sub(1)
            .and_then(|previous| self.literal_at(previous))
            .and_then(|text| text.trim_end().chars().last());
        let after = self
            .literal_at(position + 1)
            .and_then(|text| text.trim_start().chars().next());
        before.is_some_and(|character| Self::SEPARATORS_BEFORE.contains(&character))
            && after.is_some_and(|character| RustText::ARGUMENT_ENDS.contains(&character))
    }

    fn literal_at(&self, position: usize) -> Option<&str> {
        match self.parsed.pieces().get(position)? {
            Piece::Literal(literal) => Some(literal),
            Piece::Placeholder { .. }
            | Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. }
            | Piece::FormatPlaceholder { .. } => None,
        }
    }

    fn precedence(&self) -> Precedence {
        let text = self.parsed.text().trim();
        if Self::has_top_level_operator(text) {
            Precedence::Operator
        } else if text.starts_with(Self::UNARY_OPERATORS) {
            Precedence::Prefix
        } else {
            Precedence::Atom
        }
    }

    fn has_top_level_operator(text: &str) -> bool {
        RustText::new(text).has_top_level_operator()
    }

    pub fn binds_arguments(&self, places: &[bool]) -> bool {
        let order: Vec<usize> = self.parsed.placeholders().collect();
        let repeated_or_reordered = order.windows(2).any(|pair| pair[0] >= pair[1]);
        repeated_or_reordered && !places.iter().any(|place| *place)
    }

    fn inline_with_temporaries(
        &self,
        arguments: Vec<PrecededCode>,
        types: &TypeArguments<'_>,
    ) -> Result<Code, TemplateError> {
        let mut statements = Vec::new();
        let mut replaced = Vec::new();
        for (index, argument) in arguments.into_iter().enumerate() {
            let temporary = format!("{}{index}", Self::TEMPORARY_PREFIX);
            statements.push(Fragment::Newline);
            statements.extend(argument.bind(&temporary));
            replaced.push(Code::atom(temporary));
        }
        statements.push(Fragment::Newline);
        statements.extend(self.substitute(&replaced, types, &[])?.fragments);
        Ok(Code::block(vec![
            Fragment::Text("{".to_string()),
            Fragment::Indented(statements),
            Fragment::Newline,
            Fragment::Text("}".to_string()),
        ]))
    }
}

struct PieceFilling<'t> {
    template: &'t Template,
    arguments: &'t [Code],
    types: &'t TypeArguments<'t>,
}

impl PieceFilling<'_> {
    const INTO_ITERATOR: &'static str = ".into_iter()";

    fn code(&self, piece: &Piece, position: usize) -> Result<Code, TemplateError> {
        match piece {
            Piece::Literal(literal) => Ok(Code::atom(literal.clone())),
            Piece::Placeholder {
                index,
                access,
                conversion,
            } => {
                let argument = &self.arguments[*index];
                let converted = Self::converted(argument, *conversion);
                let mut code = self.argument_in_place(converted, position);
                code.fragments
                    .extend(Self::conversion_to_owned(*access, argument));
                Ok(code)
            }
            Piece::TypePlaceholder { name } => {
                self.type_code(self.types.rust_type(name), piece, position)
            }
            Piece::TypeNamePlaceholder { name } => {
                self.type_code(self.types.shown_name(name), piece, position)
            }
            Piece::BinderPlaceholder { .. } => Err(TemplateError::UnresolvedBinder(piece.clone())),
            Piece::FormatPlaceholder { .. } => Err(TemplateError::MissingArgument(piece.clone())),
        }
    }

    fn converted(argument: &Code, conversion: Option<Conversion>) -> Code {
        match conversion {
            Some(conversion) => ConvertedArgument::new(conversion).code(argument),
            None => argument.clone(),
        }
    }

    fn argument_in_place(&self, argument: Code, position: usize) -> Code {
        let template = self.template;
        if template.keeps_whole(&argument, position) || template.keeps_operator(&argument, position)
        {
            return argument;
        }
        template
            .literal_at(position + 1)
            .and_then(|next| BorrowedArray::new(&argument).as_receiver_of(next.trim_start()))
            .unwrap_or_else(|| argument.parenthesized())
    }

    fn conversion_to_owned(access: Access, argument: &Code) -> Option<Fragment> {
        (access == Access::Owned && argument.is_plain_name())
            .then(|| Fragment::Text(Self::INTO_ITERATOR.to_string()))
    }

    fn type_code(
        &self,
        found: Option<Code>,
        placeholder: &Piece,
        position: usize,
    ) -> Result<Code, TemplateError> {
        let code = Self::known_type(found, placeholder)?;
        Ok(self.type_in_place(code, position))
    }

    fn known_type(code: Option<Code>, placeholder: &Piece) -> Result<Code, TemplateError> {
        code.ok_or_else(|| TemplateError::MissingTypeArgument(placeholder.clone()))
    }

    fn type_in_place(&self, code: Code, position: usize) -> Code {
        if self.template.keeps_whole(&code, position) {
            code
        } else {
            code.parenthesized()
        }
    }
}

pub struct InlinedCalls<'t> {
    written: &'t Template,
    rewritten: Option<Template>,
    calls: Vec<InlinedCall>,
}

impl<'t> InlinedCalls<'t> {
    fn new(written: &'t Template, rewritten: Option<Template>, calls: Vec<InlinedCall>) -> Self {
        Self {
            written,
            rewritten,
            calls,
        }
    }

    pub fn template(&self) -> &Template {
        self.rewritten.as_ref().unwrap_or(self.written)
    }

    pub fn calls(&self) -> &[InlinedCall] {
        &self.calls
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::type_names::TypeNames;
    use super::*;
    use crate::core::{BinderRenames, BindingArena};
    use crate::types::{GenericId, Type, TypeDisplay};

    #[test]
    fn a_format_placeholder_needs_the_format_of_its_argument() {
        let unresolved = Template::new("println!(\"{format 0}\", {0})")
            .inline_with_types(
                TemplateArguments::Written(vec![Code::atom("x")]),
                &TypeArguments::default(),
                &[],
            )
            .map(|code| code.text());
        let format = Piece::FormatPlaceholder { index: 0 };
        assert_eq!(unresolved, Err(TemplateError::MissingArgument(format)));
    }

    #[test]
    fn a_resolved_format_placeholder_is_literal_text() {
        let template = Template::new("println!(\"{{format 0}} {format 0}\", {0})");
        let resolved = template.with_literals(&DebugFormats);
        assert_eq!(
            Template::new(resolved.text())
                .inline_with_types(
                    TemplateArguments::Written(vec![Code::atom("x")]),
                    &TypeArguments::default(),
                    &[]
                )
                .map(|code| code.text()),
            Ok("println!(\"{format 0} {:?}\", x)".to_string())
        );
    }

    struct DebugFormats;

    impl PieceLiterals for DebugFormats {
        fn literal(&self, piece: &Piece) -> Option<String> {
            matches!(piece, Piece::FormatPlaceholder { .. })
                .then(|| crate::core::PrintFormat::Debug.placeholder().to_string())
        }
    }

    fn inline(template: &str, arguments: Vec<Code>) -> String {
        Template::new(template)
            .inline_with_types(
                TemplateArguments::Written(arguments),
                &TypeArguments::default(),
                &[],
            )
            .expect("enough arguments")
            .text()
    }

    fn operator(text: &str) -> Code {
        Code::with(text, Precedence::Operator)
    }

    #[test]
    fn an_assignment_through_a_dereference_is_an_operator() {
        let template = Template::new("*{0} = {1}");
        assert_eq!(template.precedence(), Precedence::Operator);
    }

    #[test]
    fn a_lone_dereference_stays_a_prefix() {
        let template = Template::new("*{0}");
        assert_eq!(template.precedence(), Precedence::Prefix);
    }

    #[test]
    fn parenthesizes_a_dereference_before_a_spaced_method_call() {
        let dereference = Code::with("*r", Precedence::Prefix);
        assert_eq!(inline("{0} .trim()", vec![dereference]), "(*r) .trim()");
    }

    #[test]
    fn substitutes_placeholders_and_braces() {
        assert_eq!(
            inline("println!(\"{{}}\", {0})", vec![Code::atom("x")]),
            "println!(\"{}\", x)"
        );
    }

    #[test]
    fn converts_an_owned_binding_into_an_iterator() {
        assert_eq!(
            inline(
                "{owned 0}.any({1})",
                vec![Code::atom("values"), Code::atom("big")]
            ),
            "values.into_iter().any(big)"
        );
    }

    #[test]
    fn passes_an_owned_temporary_as_written() {
        let temporary = Code::atom("years.iter()");
        assert_eq!(
            inline("{owned 0}.any({1})", vec![temporary, Code::atom("big")]),
            "years.iter().any(big)"
        );
    }

    #[test]
    fn converts_an_index_in_its_place() {
        assert_eq!(
            inline(
                "&{0}[{index 1}]",
                vec![Code::atom("items"), Code::atom("i")]
            ),
            "&items[crate::rt::index(i)]"
        );
    }

    #[test]
    fn converts_a_template_that_is_one_converted_placeholder() {
        assert_eq!(
            inline("{index 0}", vec![Code::atom("i")]),
            "crate::rt::index(i)"
        );
    }

    #[test]
    fn writes_a_converted_operation_without_parentheses() {
        assert_eq!(
            inline(
                "{0}.get({index? 1})",
                vec![Code::atom("items"), operator("i + 1")]
            ),
            "items.get(usize::try_from(i + 1).unwrap_or(usize::MAX))"
        );
    }

    #[test]
    fn keeps_a_template_that_is_one_placeholder() {
        let code = Template::new("{0}")
            .inline_with_types(
                TemplateArguments::Written(vec![operator("a + b")]),
                &TypeArguments::default(),
                &[],
            )
            .expect("enough arguments");
        assert_eq!(code.text(), "a + b");
    }

    #[test]
    fn substitutes_a_named_type_placeholder() {
        assert_eq!(
            ItemType::fills("{0}.parse::<{item}>()"),
            "x.parse::<Item>()"
        );
    }

    #[test]
    fn reports_a_missing_type_argument() {
        let missing = Template::new("{target}")
            .inline_with_types(
                TemplateArguments::Written(Vec::new()),
                &TypeArguments::default(),
                &[],
            )
            .map(|code| code.text());
        assert_eq!(
            missing,
            Err(TemplateError::MissingTypeArgument(Piece::TypePlaceholder {
                name: "target".to_string()
            }))
        );
    }

    #[test]
    fn reports_a_missing_type_name() {
        for template in ["{name target}", "f({name target})"] {
            let missing = Template::new(template)
                .inline_with_types(
                    TemplateArguments::Written(Vec::new()),
                    &TypeArguments::default(),
                    &[],
                )
                .map(|code| code.text());
            assert_eq!(
                missing,
                Err(TemplateError::MissingTypeArgument(
                    Piece::TypeNamePlaceholder {
                        name: "target".to_string()
                    }
                ))
            );
        }
    }

    struct ItemType;

    impl ItemType {
        fn fills(template: &str) -> String {
            let (bindings, generics) = (BindingArena::default(), FxHashMap::default());
            let names = TypeNames::new(TypeDisplay::new(&bindings, &generics));
            let item = Type::Generic(GenericId::new(0));
            let types = TypeArguments::new(vec![("item".to_string(), item)], names, |_| {
                "Item".to_string()
            });
            Template::new(template)
                .inline_with_types(
                    TemplateArguments::Written(vec![Code::atom("x")]),
                    &types,
                    &[],
                )
                .expect("a known type")
                .text()
        }
    }

    #[test]
    fn parenthesizes_a_type_name_only_beside_an_operator() {
        let name = ItemType::fills("{name item}");
        assert_eq!(
            ItemType::fills("{name item} == {0}"),
            format!("({name}) == x")
        );
        assert_eq!(
            ItemType::fills("f({0}, {name item})"),
            format!("f(x, {name})")
        );
    }

    #[test]
    fn keeps_a_template_that_is_one_type_name() {
        let name = ItemType::fills("{name item}");
        assert!(
            name.starts_with("match std::any::type_name::<Item>()"),
            "{name}"
        );
    }

    #[test]
    fn parenthesizes_operator_arguments_before_a_method() {
        assert_eq!(
            inline("{0}.sqrt()", vec![operator("a - b")]),
            "(a - b).sqrt()"
        );
    }

    #[test]
    fn leaves_isolated_arguments_alone() {
        assert_eq!(
            inline("f({0}, {1})", vec![operator("a + b"), operator("c * d")]),
            "f(a + b, c * d)"
        );
    }

    #[test]
    fn binds_repeated_complex_arguments_to_temporaries() {
        let code = Template::new("{0} * {0}")
            .inline_with_types(
                TemplateArguments::Written(vec![Code::atom("next()")]),
                &TypeArguments::default(),
                &[],
            )
            .unwrap();
        assert_eq!(code.precedence, Precedence::Block);
        assert!(code.text().contains("let template_argument_0 = next();"));
    }

    #[test]
    fn removes_a_called_placeholder() {
        let template = Template::new("{0}.sort_by(|left, right| {1}(left, right).cmp(&0))");
        assert_eq!(
            template.without_call(1).expect("a call").text(),
            "{0}.sort_by(|left, right| {1}.cmp(&0))"
        );
    }

    #[test]
    fn removes_a_borrowed_call() {
        let template = Template::new("f({&1}(a))");
        assert_eq!(template.without_call(1).expect("a call").text(), "f({&1})");
    }

    #[test]
    fn leaves_a_placeholder_without_a_call_alone() {
        let template = Template::new("{0}.len()");
        assert!(template.without_call(0).is_none());
    }

    #[test]
    fn reports_a_call_without_a_closing_parenthesis() {
        let template = Template::new("{0}(a");
        assert!(template.without_call(0).is_none());
    }

    #[test]
    fn reports_a_missing_argument() {
        let missing = Template::new("{0} + {1}")
            .inline_with_types(
                TemplateArguments::Written(vec![Code::atom("x")]),
                &TypeArguments::default(),
                &[],
            )
            .map(|code| code.text());
        let second = Template::new("{1}").parsed.pieces()[0].clone();
        assert_eq!(missing, Err(TemplateError::MissingArgument(second)));
    }

    #[test]
    fn renames_each_binder_use() {
        let template =
            Template::new("{0}.sort_by(|{!left}, {!right}| {1}({!left}, {!right}).cmp(&0))");
        let renames = [
            ("left".to_string(), "left_2".to_string()),
            ("right".to_string(), "right".to_string()),
        ];
        let renamed = template.with_literals(&BinderRenames::new(&renames));
        assert_eq!(
            renamed.text(),
            "{0}.sort_by(|left_2, right| {1}(left_2, right).cmp(&0))"
        );
    }

    #[test]
    fn reports_an_unresolved_binder() {
        let error = Template::new("|{!left}| {!left}")
            .inline_with_types(
                TemplateArguments::Written(Vec::new()),
                &TypeArguments::default(),
                &[],
            )
            .map(|code| code.text());
        assert_eq!(
            error,
            Err(TemplateError::UnresolvedBinder(Piece::BinderPlaceholder {
                name: "left".to_string()
            }))
        );
    }

    #[test]
    fn removes_each_call_that_is_inlined() {
        let template = Template::new("{0}.sort_by(|left, right| {1}(left, right).cmp(&0))");
        let inlined = template.without_inlined_calls(2, |_, _| true);
        assert_eq!(
            inlined.template().text(),
            "{0}.sort_by(|left, right| {1}.cmp(&0))"
        );
        let calls: Vec<(usize, Vec<&str>)> = inlined
            .calls()
            .iter()
            .map(|call| (call.position(), call.arguments()))
            .collect();
        assert_eq!(calls, [(1, vec!["left", "right"])]);
    }

    #[test]
    fn keeps_a_call_that_is_not_inlined() {
        let template = Template::new("{0}.sort_by(|left, right| {1}(left, right).cmp(&0))");
        let inlined = template.without_inlined_calls(2, |_, _| false);
        assert_eq!(inlined.template().text(), template.text());
        assert!(inlined.calls().is_empty());
    }

    #[test]
    fn a_repeated_placeholder_binds_its_arguments() {
        assert!(Template::new("{0} * {0}").binds_arguments(&[false]));
    }

    #[test]
    fn a_mutable_place_is_never_bound() {
        assert!(!Template::new("{0} = {0} + 1").binds_arguments(&[true]));
    }

    #[test]
    fn runs_the_statements_of_an_argument_before_its_binding() {
        let statements = vec![Fragment::Text("let owner = make();".to_string())];
        let argument = PrecededCode::new(statements, Code::atom("owner.get()"));
        let text = Template::new("{0} * {0}")
            .inline_with_types(
                TemplateArguments::Bound(vec![argument]),
                &TypeArguments::default(),
                &[],
            )
            .expect("enough arguments")
            .text();
        let owner = text.find("let owner = make();").expect("the statement");
        let binding = text
            .find("let template_argument_0 = owner.get();")
            .expect("the binding");
        assert!(owner < binding);
    }

    #[test]
    fn keeps_a_call_it_cannot_remove() {
        let template = Template::new("{0}(a");
        let inlined = template.without_inlined_calls(1, |_, _| true);
        assert_eq!(inlined.template().text(), "{0}(a");
        assert!(inlined.calls().is_empty());
    }

    #[test]
    fn binds_every_argument_when_one_needs_a_binding() {
        let arguments = TemplateArguments::Written(vec![Code::atom("x"), Code::atom("next()")]);
        let text = Template::new("{1} + {0} + {0}")
            .inline_with_types(arguments, &TypeArguments::default(), &[])
            .expect("enough arguments")
            .text();
        assert!(text.contains("let template_argument_1 = next();"));
    }
}
