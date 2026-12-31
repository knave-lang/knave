mod drop_clause;
mod drop_clause_problems;
mod marked_head;
mod marked_head_problems;
mod print_format_clause;
mod stated_clauses;

use std::rc::Rc;

use self::drop_clause::DropClause;
use self::marked_head::MarkedHead;
use self::stated_clauses::StatedClauses;
use super::Expander;
use super::conversion_problems::ConversionProblems;
use super::namespace_problems::NamespaceProblems;
use super::problems::{ExpandProblems, ParameterExample};
use super::shape::Shape;
use super::type_parameters::Parameterized;
use super::type_placeholder_problems::TypePlaceholderProblems;
use crate::core::{
    BindingId, CoreModule, DefinitionForm, EnumRust, Item, ItemKind, ParameterMarks,
    ParsedTemplate, Piece, RustTypeDeclaration, TemplateBraces, TypeBinder, TypeExpr,
};
use crate::diagnostic::Diagnostic;
use crate::reader::{Form, FormKind};

impl Expander<'_> {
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
        let stated = StatedClauses::split(&shape, self.context.module, &self.modules)?;
        let items = stated.items();
        self.reject_misplaced_where(&shape, items)?;
        let body = vec![items[2].clone()];
        let (parameterized, marks) = self.lower_marked_head(&shape, &items[1], body)?;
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
                marks,
                template: Rc::new(template),
                clauses,
                format: stated.format(),
                drop: stated.drop(),
            }),
            span: form.span(),
            hidden: false,
        });
        Ok(())
    }

    fn lower_marked_head(
        &mut self,
        shape: &Shape<'_>,
        head: &Form,
        body: Vec<Form>,
    ) -> Result<(Parameterized, ParameterMarks), Diagnostic> {
        let head = MarkedHead::read(shape, head)?;
        let parameterized = self.lower_head(shape, head.unmarked(), body)?;
        self.reject_lifetime_parameter(&parameterized.binders)?;
        Ok((parameterized, head.into_marks()))
    }

    fn reject_lifetime_parameter(&self, binders: &[TypeBinder]) -> Result<(), Diagnostic> {
        match binders.iter().find(|binder| binder.lifetime) {
            Some(binder) => Err(NamespaceProblems::wrong_namespace(
                self.tables.bindings.get(binder.variable).name(),
                "a type parameter",
                binder.span,
            )),
            None => Ok(()),
        }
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
        if items.len() <= StatedClauses::RUST_TYPE_PARTS {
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
        items[StatedClauses::RUST_TYPE_PARTS..]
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
        let drop = drop.stated_in(self.context.module, &self.modules)?;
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
        let named = template.pieces().iter().find(|piece| {
            piece.type_parameter().is_some() || matches!(piece, Piece::BinderPlaceholder { .. })
        });
        if let Some(named) = named {
            return Err(ExpandProblems::type_placeholder_in_type_template(
                shape.written_name(),
                &named.written(),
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
