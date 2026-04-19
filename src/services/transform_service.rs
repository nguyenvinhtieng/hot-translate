use crate::config::AppConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Translate,
    Polite,
    Grammar,
}

impl Mode {
    pub fn key(&self) -> &'static str {
        match self {
            Mode::Translate => "translate",
            Mode::Polite => "polite",
            Mode::Grammar => "grammar",
        }
    }
}

/// FAKE transformation API — replace with a real call (e.g. Ollama) later.
///
/// Behavior:
///   translate → `[VI] <text>`
///   polite    → `Please, <text>`
///   grammar   → `<text> (fixed grammar)`
///
/// These are controlled by `config.prompts.{translate|polite|grammar}` using
/// `{text}` as the substitution placeholder, so users can customize without
/// touching the code.
pub fn transform(mode: Mode, input: &str, config: &AppConfig) -> String {
    let template = config.template_for(mode.key());
    template.replace("{text}", input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let cfg = AppConfig::default();
        assert_eq!(transform(Mode::Translate, "hello", &cfg), "[VI] hello");
        assert_eq!(transform(Mode::Polite, "close the door", &cfg), "Please, close the door");
        assert_eq!(
            transform(Mode::Grammar, "he go to school", &cfg),
            "he go to school (fixed grammar)"
        );
    }
}
