use crate::cli::error_location::ModuleLoader;
use crate::expand::EvaluationSurvey;

pub struct EvaluationRound<Forms> {
    pub forms: Forms,
    pub survey: EvaluationSurvey,
    pub loaders: Vec<ModuleLoader>,
}
