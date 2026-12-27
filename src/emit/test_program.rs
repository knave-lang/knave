use super::callee_definitions::CalleeDefinitions;
use super::plan::EmitPlan;
use super::short_form::ShortForm;
use crate::ownership::OwnershipChecker;
use crate::types::{
    DefinitionTable, InstantiationReport, TypedArgument, TypedExpr, TypedExprKind, TypedProgram,
    TypedProgramFixture,
};

pub struct TestProgram {
    source: &'static str,
    fixture: TypedProgramFixture,
}

impl TestProgram {
    pub fn new(source: &'static str) -> Self {
        let mut fixture = TypedProgramFixture::new(source);
        OwnershipChecker::record_regions(fixture.program_mut());
        Self { source, fixture }
    }

    pub fn with_inferred_modes(source: &'static str) -> Self {
        let mut fixture = TypedProgramFixture::new(source);
        OwnershipChecker::waived(fixture.program_mut(), &InstantiationReport::default());
        Self { source, fixture }
    }

    pub fn program(&self) -> &TypedProgram {
        self.fixture.program()
    }

    pub fn plan(&self) -> EmitPlan<'_> {
        let program = self.fixture.program();
        EmitPlan::build(
            program,
            &program.ownership.reach,
            DefinitionTable::of(program),
        )
        .unwrap_or_else(|_| panic!("the source defines main"))
    }

    pub fn short_form<'p>(plan: &'p EmitPlan<'p>) -> ShortForm<'p> {
        ShortForm::new(CalleeDefinitions::new(plan))
    }

    pub fn last_let_value(&self, function: &str) -> &TypedExpr {
        self.fixture.last_let_value(function)
    }

    pub fn definition(&self, function: &str) -> &TypedExpr {
        self.fixture.definition_value(function)
    }

    pub fn arguments(call: &TypedExpr) -> &[TypedArgument] {
        match &call.kind {
            TypedExprKind::Call(_, arguments) => arguments,
            _ => panic!("the expression is a call"),
        }
    }

    pub fn callee(call: &TypedExpr) -> &TypedExpr {
        match &call.kind {
            TypedExprKind::Call(callee, _) => callee,
            _ => panic!("the expression is a call"),
        }
    }

    pub fn path_to<'e>(&self, expr: &'e TypedExpr, text: &str) -> Vec<&'e TypedExpr> {
        let is_built = matches!(
            expr.kind,
            TypedExprKind::Call(..) | TypedExprKind::Struct(_)
        );
        if is_built && self.text(expr) == text {
            return vec![expr];
        }
        for child in expr.children() {
            let mut path = self.path_to(child, text);
            if !path.is_empty() {
                path.insert(0, expr);
                return path;
            }
        }
        Vec::new()
    }

    pub fn text(&self, expr: &TypedExpr) -> &'static str {
        &self.source[expr.span.range()]
    }
}
