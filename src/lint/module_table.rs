use super::body_findings::BodyFindings;
use super::definition_reach::UnreachedDefinition;
use super::effect_free_values::EffectFreeValues;
use super::export_use::ExportUse;
use super::linted_module::LintedModule;
use super::module_findings::ModuleFindings;
use super::note_forms::NoteForms;
use super::rule_target::RuleTarget;
use super::spanned_forms::SpannedForms;
use super::target_tables::TargetTables;
use std::rc::Rc;

use crate::core::{
    BindingId, BindingKind, CoreModule, DefinitionForm, Import, ImportedName, KernelForm,
    Provenance,
};
use crate::diagnostic::Diagnostic;
use crate::expand::Program;
use crate::interpret::{ListNesting, Value};
use crate::reader::Form;
use crate::source::{SourceMap, Span};

pub struct ModuleTable<'p> {
    program: &'p Program,
    sources: &'p SourceMap,
    findings: ModuleFindings<'p>,
    effect_free_values: EffectFreeValues<'p>,
}

impl<'p> ModuleTable<'p> {
    const MACRO_ONLY: &'static str = "macro";
    const MODULE_READ: &'static str = "module-read";
    const REBUILT: &'static str = "rebuilt";
    const MACRO_CALL: &'static str = "macro-call";
    const MEMBERS: &'static str = "members";
    const USED_IN_MODULE: &'static str = "used-in-module";

    pub fn new(program: &'p Program, sources: &'p SourceMap, findings: ModuleFindings<'p>) -> Self {
        Self {
            program,
            sources,
            findings,
            effect_free_values: EffectFreeValues::new(program),
        }
    }

    pub fn target(
        &self,
        linted: &LintedModule,
        source: Option<Value>,
    ) -> Result<RuleTarget, Diagnostic> {
        let module = linted.module();
        let recorded = module.lint_facts.imports();
        let span = linted.span();
        let definitions = self
            .findings
            .reach
            .unreached_in(module.id)
            .iter()
            .map(|definition| self.definition(definition, span))
            .collect();
        let imports = recorded.iter().map(|import| self.import(import)).collect();
        let bodies = BodyFindings::of(module, self.program, &self.effect_free_values);
        let parts = vec![
            SpannedForms::list(definitions, span),
            SpannedForms::list(imports, span),
            SpannedForms::list(NoteForms::of(module, span), span),
            SpannedForms::list(self.test_only_exports(module, span), span),
            SpannedForms::number(self.line_count(module) as i128, span.start()),
            SpannedForms::list(bodies.discarded_values, span),
            SpannedForms::list(bodies.single_pass_calls, span),
        ];
        let facts = ListNesting::form_list(parts, span).map_err(|deep| deep.at(span))?;
        Ok(RuleTarget::new(
            TargetTables::Module { facts, source },
            module.path.as_str().into(),
            span,
        ))
    }

    fn line_count(&self, module: &CoreModule) -> usize {
        self.sources.file(module.source).text().lines().count()
    }

    fn test_only_exports(&self, module: &CoreModule, span: Span) -> Vec<Form> {
        let Some(test_only) = self.findings.test_only else {
            return Vec::new();
        };
        module
            .definitions()
            .filter_map(|(binding, _)| {
                let used = test_only.use_of(binding, &self.program.bindings)?;
                Some(self.test_only_export(binding, used, span))
            })
            .collect()
    }

    fn test_only_export(&self, binding: BindingId, used: ExportUse, span: Span) -> Form {
        let mut parts = vec![self.binder(binding, span)];
        if used == ExportUse::ItsModuleAndTests {
            parts.push(SpannedForms::symbol(Self::USED_IN_MODULE, span));
        }
        SpannedForms::list(parts, span)
    }

    fn definition(&self, definition: &UnreachedDefinition, span: Span) -> Form {
        let readers = definition
            .readers
            .iter()
            .map(|reader| self.binder(*reader, span))
            .collect();
        SpannedForms::list(
            vec![
                self.binder(definition.binding, span),
                SpannedForms::list(readers, span),
            ],
            span,
        )
    }

    fn import(&self, import: &Import) -> Form {
        let span = import.span;
        let unread = import
            .names
            .iter()
            .enumerate()
            .filter(|(_, name)| !name.used)
            .map(|(position, name)| self.unread_name(name, import.members_of(position)))
            .collect();
        let mut parts = vec![
            SpannedForms::kernel_head(KernelForm::Definition(DefinitionForm::Use), span),
            SpannedForms::number(import.listed as i128, span),
            SpannedForms::list(unread, span),
        ];
        if import.module_read {
            parts.push(SpannedForms::symbol(Self::MODULE_READ, span));
        }
        if import.provenance == Provenance::ThroughMacroCall {
            parts.push(SpannedForms::symbol(Self::MACRO_CALL, span));
        }
        if self.program.macro_calls.origins.is_macro_call(span) {
            parts.push(SpannedForms::symbol(Self::REBUILT, span));
        }
        SpannedForms::list(parts, span)
    }

    fn unread_name<'i>(
        &self,
        name: &ImportedName,
        members: impl Iterator<Item = &'i Rc<str>>,
    ) -> Form {
        let written = &name.written;
        let span = written.span;
        let mut parts = vec![SpannedForms::symbol(written.text(self.sources), span)];
        if self.brings_only_macros(name) {
            parts.push(SpannedForms::symbol(Self::MACRO_ONLY, span));
        }
        let mut listed = vec![SpannedForms::symbol(Self::MEMBERS, span)];
        listed.extend(members.map(|member| SpannedForms::symbol(member, span)));
        if listed.len() > 1 {
            parts.push(SpannedForms::list(listed, span));
        }
        SpannedForms::list(parts, span)
    }

    fn brings_only_macros(&self, name: &ImportedName) -> bool {
        name.written.bindings.iter().all(|binding| {
            matches!(
                self.program.bindings.get(binding).kind(),
                BindingKind::Macro(_)
            )
        })
    }

    fn binder(&self, binding: BindingId, span: Span) -> Form {
        let info = self.program.bindings.get(binding);
        SpannedForms::symbol(info.name(), info.span().unwrap_or(span))
    }
}
