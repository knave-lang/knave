use super::body_exits::BodyExits;
use super::body_facts::BodyFacts;
use super::body_flow::BodyFlow;
use super::closure::Closure;
use super::closure_locals::ClosureLocals;
use super::closures_called_once::ClosuresCalledOnce;
use super::copied_closures::CopiedClosures;
use super::hiding_locals::HidingLocals;
use super::holdings::Holdings;
use super::left_arms::LeftArms;
use super::lender::Lender;
use super::loan_rules::LoanRules;
use super::local_scopes::LocalScopes;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::opaque_results::OpaqueResults;
use super::open_locals::OpenLocals;
use super::operand_evaluation::OperandEvaluation;
use super::point_id::PointId;

pub struct BodyBuilder<'w> {
    flow: BodyFlow,
    loops: LoopHeads<'w>,
    closures: ClosureLocals<'w>,
    open_locals: OpenLocals,
    arms: LeftArms<'w>,
}

impl<'w> From<&'w LoanRules<'w>> for BodyBuilder<'w> {
    fn from(rules: &'w LoanRules<'w>) -> Self {
        Self {
            flow: BodyFlow::default(),
            loops: LoopHeads::default(),
            closures: ClosureLocals {
                hiding: HidingLocals::new(rules),
                copied: CopiedClosures::new(rules),
                called_once: ClosuresCalledOnce::default(),
            },
            open_locals: OpenLocals::default(),
            arms: LeftArms::default(),
        }
    }
}

impl<'w> BodyBuilder<'w> {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        self.flow.graph.join(before)
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        Lender::new(&mut self.flow, &self.closures.copied, point)
    }

    pub fn operands(&mut self) -> OperandEvaluation<'_> {
        OperandEvaluation::new(&mut self.flow)
    }

    pub fn scopes(&mut self) -> LocalScopes<'_, 'w> {
        LocalScopes::new(&mut self.flow, &mut self.open_locals, &mut self.arms)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.flow.graph, &mut self.loops)
    }

    pub fn closures(&mut self) -> &mut ClosureLocals<'w> {
        &mut self.closures
    }

    pub fn into_facts(
        self,
        returned: Holdings,
        closures: Vec<Closure<'w>>,
        results: OpaqueResults,
    ) -> BodyFacts<'w> {
        let BodyFlow {
            graph,
            loans,
            regions,
        } = self.flow;
        BodyFacts::new(graph, loans, regions.into_regions())
            .leaving_by(BodyExits {
                returned,
                arms: self.arms.into_exits(),
            })
            .with_closures(closures, results)
    }
}
