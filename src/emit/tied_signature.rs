use knave_expand::mangle::NameMangler;

use super::signature_parts::SignatureParts;

pub(super) struct TiedSignature {
    parts: SignatureParts,
}

impl TiedSignature {
    const CLOSURE: &'static str = "closure";

    pub(super) fn new(parts: SignatureParts) -> Self {
        Self { parts }
    }

    pub(super) fn helper_name(closure: &str) -> String {
        format!("{}_signature", NameMangler::local(closure))
    }

    pub(super) fn has_opaque_result(&self) -> bool {
        self.parts.has_opaque_result
    }

    pub(super) fn helper(&self, name: &str) -> String {
        let closure = Self::CLOSURE;
        let bound = self.bound();
        let closure_type = self.parts.generics.closure_type(&bound);
        let declared = self
            .parts
            .generics
            .before_closure_type(closure_type, &bound);
        format!(
            "fn {name}{declared}({closure}: {closure_type}) -> {closure_type}{} {{ {closure} }}",
            self.parts.generics.where_clause()
        )
    }

    pub(super) fn call_head(&self, helper: &str) -> String {
        format!("{helper}{}(", self.parts.generics.turbofish())
    }

    pub(super) fn function_header(&self, name: &str, parameters: &[String]) -> String {
        let declared = self.parts.generics.after_lifetimes(&self.parts.lifetimes);
        let parameters: Vec<String> = parameters
            .iter()
            .zip(&self.parts.parameters)
            .map(|(parameter, ty)| format!("{parameter}: {ty}"))
            .collect();
        format!(
            "fn {name}{declared}({}) -> {}{}{} ",
            parameters.join(", "),
            self.parts.result,
            self.parts.precise_capture,
            self.parts.generics.where_clause()
        )
    }

    fn bound(&self) -> String {
        format!(
            "for<{}> {}({}) -> {}",
            self.parts.lifetimes.join(", "),
            self.parts.kind.keyword(),
            self.parts.parameters.join(", "),
            self.parts.result
        )
    }
}
