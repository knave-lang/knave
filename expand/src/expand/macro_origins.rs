mod form_writers;
mod macro_calls;
mod received_forms;

use std::rc::Rc;

use super::binder_reach::BinderReach;
use super::binder_site::BinderSite;
use super::call_origins::CallOrigins;
use super::expanded_call::ExpandedCall;
use super::introduced_names::IntroducedNames;
use super::introducing_macros::IntroducingMacros;
use crate::core::BindingId;
use crate::reader::{Form, FormWriter};
use crate::scope::{Scope, Scopes};
use crate::source::SourceMap;
pub use form_writers::FormWriters;
pub use macro_calls::MacroCalls;
pub use received_forms::ReceivedForms;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct MacroOrigins {
    pub calls: CallOrigins,
    pub introduced: IntroducedNames,
    #[serde(skip)]
    pub introducing_macros: IntroducingMacros,
    #[serde(skip)]
    pub form_writers: FormWriters,
}

impl MacroOrigins {
    pub(super) fn define(
        &mut self,
        defined: BindingId,
        definition: &Form,
        head_writer: Option<Scope>,
    ) {
        self.introducing_macros.define(defined, head_writer);
        let template = definition.as_list().and_then(|items| items.last());
        self.form_writers
            .define(defined, template.and_then(FormWriter::of));
    }

    pub(super) fn record(&mut self, introduction: Scope, call: &ExpandedCall<'_>) {
        self.introducing_macros.record(introduction, call);
        self.form_writers.record(introduction, call);
    }

    pub(super) fn into_calls(self) -> MacroCalls {
        MacroCalls {
            origins: Rc::new(self.calls),
            form_writers: self.form_writers,
            received_forms: self.introducing_macros.forms_received_by_the_program(),
        }
    }

    pub(super) fn reach(
        &self,
        scopes: &Scopes,
        sources: &SourceMap,
        site: &BinderSite<'_>,
    ) -> Option<BinderReach> {
        let binder = site.symbol();
        if !scopes.introductions().carried_by(binder) {
            return Some(BinderReach::Written {
                binder: site.span(),
            });
        }
        let writer = self.introducing_macros.project_writer_of(binder)?;
        let written = self
            .introduced
            .first_written_at(site.span(), binder.name())
            .unwrap_or(site.span());
        if writer.passed_in(site, sources, written) {
            return Some(BinderReach::PassedIn {
                binder: written,
                call: site.span(),
            });
        }
        Some(BinderReach::InMacro {
            binder: written,
            call: site.span(),
            introducing_macro: writer.name(),
        })
    }
}
