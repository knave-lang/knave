mod drop_clause;
mod drop_clause_problems;

use std::rc::Rc;

use self::drop_clause::DropClause;
use super::Expander;
use super::conversion_problems::ConversionProblems;
use super::namespace_problems::NamespaceProblems;
use super::problems::{ExpandProblems, ParameterExample};
use super::shape::Shape;
use super::type_placeholder_problems::TypePlaceholderProblems;
use crate::core::{
    BindingId, CoreModule, DefinitionForm, EnumRust, Item, ItemKind, ParsedTemplate, Piece,
    PrintFormat, RustTypeDeclaration, TemplateBraces, TypeBinder, TypeExpr,
};
use crate::diagnostic::Diagnostic;
use crate::reader::{Form, FormKind};

impl Expander<'_> {
    const RUST_TYPE_PARTS: usize = 3;
    const RUST_CLAUSE_PARTS: usize = 2;
    const CLAUSE_TYPE_PARAMETERS: usize = 1;
    const RUST_CLAUSE_HELP: &'static str =
        "write it as `(rust \"Path\")` or `(rust \"Path\" bare)`";

    pub(super) fn lower_rust_type(
        &mut self,
        binding: BindingId,
        form: &Form,
        core: &mut CoreModule,
    ) -> Result<(), Diagnostic> {
        let shape = self.definition_shape(DefinitionForm::RustType, form);
        let (format, items) = PrintFormatClause::split(&shape, Self::RUST_TYPE_PARTS)?;
        let (drop, items) = DropClause::split(&shape, &items, Self::RUST_TYPE_PARTS)?;
        let drop = drop.stated_in(self.current_module, &self.modules)?;
        let items = items.as_slice();
        self.reject_misplaced_where(&shape, items)?;
        let body = vec![items[2].clone()];
        let (head, unsized_parameters) = Self::mark_unsized_parameters(&items[1]);
        let parameterized = self.lower_head(&shape, &head, body)?;
        if let Some(binder) = parameterized.binders.iter().find(|binder| binder.lifetime) {
            return Err(NamespaceProblems::wrong_namespace(
                self.tables.bindings.get(binder.variable).name(),
                "a type parameter",
                binder.span,
            ));
        }
        let template_form = &parameterized.body[0];
        let template = Self::type_template(&shape, template_form)?;
        Self::check_type_placeholders(
            &shape,
            &template,
            &parameterized.binders,
            self.tables.bindings.get(binding).name(),
            template_form,
        )?;
        let clauses =
            self.lower_rust_type_clauses(&shape, form, items, parameterized.binders.len())?;
        core.items.push(Item {
            kind: ItemKind::RustType(RustTypeDeclaration {
                binding,
                binders: parameterized.binders,
                unsized_parameters,
                template: Rc::new(template),
                clauses,
                format,
                drop,
            }),
            span: form.span(),
            hidden: false,
        });
        Ok(())
    }

    fn mark_unsized_parameters(head: &Form) -> (Form, Vec<usize>) {
        let Some([name, parameters @ ..]) = head.as_list() else {
            return (head.clone(), Vec::new());
        };
        let mut unsized_parameters = Vec::new();
        let mut parts = vec![name.clone()];
        for (position, parameter) in parameters.iter().enumerate() {
            match parameter.as_list() {
                Some([variable, word]) if Self::is_unsized_word(word) => {
                    unsized_parameters.push(position);
                    parts.push(variable.clone());
                }
                _ => parts.push(parameter.clone()),
            }
        }
        (
            Form::new(FormKind::List(parts), head.span()),
            unsized_parameters,
        )
    }

    fn is_unsized_word(form: &Form) -> bool {
        form.as_symbol()
            .is_some_and(|symbol| symbol.name() == TypeBinder::UNSIZED)
    }

    fn reject_misplaced_where(&self, shape: &Shape<'_>, items: &[Form]) -> Result<(), Diagnostic> {
        match self.misplaced_where(&items[2..]) {
            Some(span) => Err(ExpandProblems::parameters_on_name(
                shape.written_name(),
                span,
            )),
            None => Ok(()),
        }
    }

    fn lower_rust_type_clauses(
        &mut self,
        shape: &Shape<'_>,
        form: &Form,
        items: &[Form],
        parameters: usize,
    ) -> Result<Vec<(TypeExpr, Rc<ParsedTemplate>)>, Diagnostic> {
        if items.len() <= Self::RUST_TYPE_PARTS {
            return Ok(Vec::new());
        }
        if parameters != Self::CLAUSE_TYPE_PARAMETERS {
            let name = shape.symbol(self.head_name(shape, &items[1])?)?;
            return Err(ExpandProblems::rust_type_clauses_need_one_parameter(
                shape.written_name(),
                name.name(),
                parameters,
                items[1].span(),
            ));
        }
        items[Self::RUST_TYPE_PARTS..]
            .iter()
            .map(|clause| self.lower_rust_type_clause(shape, form, clause))
            .collect()
    }

    fn lower_rust_type_clause(
        &mut self,
        shape: &Shape<'_>,
        form: &Form,
        clause: &Form,
    ) -> Result<(TypeExpr, Rc<ParsedTemplate>), Diagnostic> {
        let Some([target, template_form]) = clause.as_list() else {
            return Err(shape.malformed(form));
        };
        let target = self.lower_type(target)?;
        let template = Self::type_template(shape, template_form)?;
        if let Some(index) = template
            .placeholders()
            .find(|index| *index >= Self::CLAUSE_TYPE_PARAMETERS)
        {
            return Err(TypePlaceholderProblems::new(
                index,
                Self::CLAUSE_TYPE_PARAMETERS,
                template_form.span(),
            )
            .in_clause());
        }
        Ok((target, Rc::new(template)))
    }

    pub(super) fn starts_rust_clause(form: &Form) -> bool {
        form.as_list()
            .and_then(<[Form]>::first)
            .and_then(Form::as_symbol)
            .is_some_and(|symbol| symbol.name() == EnumRust::CLAUSE)
    }

    pub(super) fn enum_rust(
        &self,
        shape: &Shape,
        clause: &Form,
        parameters: usize,
    ) -> Result<EnumRust, Diagnostic> {
        let items = clause
            .as_list()
            .expect("the caller checks that the rust clause is a list");
        let path = items
            .get(1)
            .ok_or_else(|| Self::malformed_rust_clause(shape, clause))?;
        let (drop, items) = DropClause::split(shape, items, Self::RUST_CLAUSE_PARTS)?;
        let drop = drop.stated_in(self.current_module, &self.modules)?;
        let bare = Self::bare_clause(shape, clause, &items[Self::RUST_CLAUSE_PARTS..])?;
        let FormKind::String(text) = path.kind() else {
            return Err(Self::malformed_rust_clause(shape, clause));
        };
        if TemplateBraces::appear_in(text) {
            if bare {
                return Err(Self::malformed_rust_clause(shape, clause));
            }
            let template = Self::type_template(shape, path)?;
            return Ok(EnumRust {
                path: Rc::clone(text),
                template: Rc::new(template),
                template_clause: true,
                bare: false,
                drop,
            });
        }
        let template = Self::enum_rust_template(text, parameters);
        Ok(EnumRust {
            path: Rc::clone(text),
            template: Rc::new(template),
            template_clause: false,
            bare,
            drop,
        })
    }

    fn bare_clause(shape: &Shape, clause: &Form, rest: &[Form]) -> Result<bool, Diagnostic> {
        match rest {
            [] => Ok(false),
            [word]
                if word
                    .as_symbol()
                    .is_some_and(|symbol| symbol.name() == EnumRust::BARE_WORD) =>
            {
                Ok(true)
            }
            _ => Err(Self::malformed_rust_clause(shape, clause)),
        }
    }

    fn enum_rust_template(path: &str, parameters: usize) -> ParsedTemplate {
        let arguments: Vec<String> = (0..parameters)
            .map(|index| format!("{{{index}}}"))
            .collect();
        let template = if arguments.is_empty() {
            path.to_string()
        } else {
            format!("{path}<{}>", arguments.join(", "))
        };
        ParsedTemplate::parse(&template)
            .expect("a path holds no brace, so only the appended placeholders open one")
    }

    fn malformed_rust_clause(shape: &Shape, clause: &Form) -> Diagnostic {
        shape.malformed_with_help(clause, Self::RUST_CLAUSE_HELP)
    }

    fn type_template(shape: &Shape, template_form: &Form) -> Result<ParsedTemplate, Diagnostic> {
        let template = ParsedTemplate::parse(shape.string(template_form)?)
            .map_err(|_| ExpandProblems::malformed_type_template(template_form.span()))?;
        if template.borrows_any() {
            return Err(ExpandProblems::borrowed_type_placeholder(
                template_form.span(),
            ));
        }
        if let Some((position, _)) = Piece::conversions_in(template.pieces()).next() {
            return Err(ConversionProblems::in_type_template(
                position,
                template_form.span(),
            ));
        }
        if let Some(name) = template.binder_names().first().copied() {
            return Err(ExpandProblems::type_placeholder_in_type_template(
                shape.written_name(),
                &format!("!{name}"),
                template_form.span(),
            ));
        }
        if let Some(name) = template.type_placeholders().next() {
            return Err(ExpandProblems::type_placeholder_in_type_template(
                shape.written_name(),
                name,
                template_form.span(),
            ));
        }
        Ok(template)
    }

    pub(super) fn check_type_placeholders(
        shape: &Shape<'_>,
        template: &ParsedTemplate,
        binders: &[TypeBinder],
        name: &str,
        template_form: &Form,
    ) -> Result<(), Diagnostic> {
        if let Some(index) = template
            .placeholders()
            .find(|index| *index >= binders.len())
        {
            let placeholders = template
                .placeholders()
                .max()
                .map_or(0, |placeholder| placeholder + 1);
            let example = ParameterExample {
                spelling: shape.template_spelling(),
                definer: shape.written_name(),
                name,
                template: template.text(),
                placeholders,
            };
            return Err(
                TypePlaceholderProblems::new(index, binders.len(), template_form.span())
                    .declared_on_name(&example),
            );
        }
        let unused = binders.iter().enumerate().find(|(index, _)| {
            !template
                .placeholders()
                .any(|placeholder| placeholder == *index)
        });
        match unused {
            Some((index, binder)) => {
                Err(ExpandProblems::unused_type_placeholder(index, binder.span))
            }
            None => Ok(()),
        }
    }
}

struct PrintFormatClause;

impl PrintFormatClause {
    const HELP: &'static str = "the one format a `rust-type` names is `(format debug)`";

    fn split(shape: &Shape<'_>, parts: usize) -> Result<(PrintFormat, Vec<Form>), Diagnostic> {
        let items = shape.at_least(parts)?;
        let mut format = PrintFormat::default();
        let mut kept = items[..parts].to_vec();
        for item in &items[parts..] {
            match Self::word(item) {
                Some(word) => format = Self::named(shape, item, word)?,
                None => kept.push(item.clone()),
            }
        }
        Ok((format, kept))
    }

    fn word(clause: &Form) -> Option<&str> {
        let [head, word] = clause.as_list()? else {
            return None;
        };
        let head = head.as_symbol()?;
        (head.name() == PrintFormat::CLAUSE).then_some(word.as_symbol()?.name())
    }

    fn named(shape: &Shape<'_>, clause: &Form, word: &str) -> Result<PrintFormat, Diagnostic> {
        PrintFormat::named(word).ok_or_else(|| shape.malformed_with_help(clause, Self::HELP))
    }
}
