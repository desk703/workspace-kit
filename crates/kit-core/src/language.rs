/// Language for generated cards and workspace or task instructions. Custom text stays intact.
#[derive(Clone, Copy, Debug, Default)]
pub enum Language {
    /// Generate English labels and guidance by default.
    #[default]
    English,
    /// Generate Chinese labels and guidance.
    Chinese,
}

impl Language {
    pub(crate) fn text<'a>(self, en: &'a str, zh: &'a str) -> &'a str {
        match self {
            Self::English => en,
            Self::Chinese => zh,
        }
    }
}
