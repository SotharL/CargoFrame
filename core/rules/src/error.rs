//! Why a value was not found.

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleError {
    #[error("{}", cargoframe_i18n::tf("no file matches \"{value}\" in the project folder", &[("value", &.0)]))]
    FileNotFound(String),
    #[error("{}", cargoframe_i18n::tf("the file is larger than the {value} byte limit for this rule", &[("value", &.0)]))]
    TooLarge(u64),
    #[error("{}", cargoframe_i18n::tf("the file could not be read: {value}", &[("value", &.0)]))]
    Unreadable(String),
    #[error(
        "{}",
        cargoframe_i18n::t(
            "the file must be a name or a path inside the project folder (no .., no drive letter)"
        )
    )]
    BadFile,
    #[error("{}", cargoframe_i18n::t("the query found no value"))]
    NoValue,
    #[error("{}", cargoframe_i18n::t("there is no project folder to read from"))]
    NoProject,
    /// A value found the way CargoFrame no longer finds values ([`crate::Find::Retired`]).
    #[error("{}", crate::find::retired(.0))]
    Retired(String),
}
