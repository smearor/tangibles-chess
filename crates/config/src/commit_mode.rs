use serde::Deserialize;
use serde::Serialize;
use smearor_commons_i18n::HasL10nKey;

/// When a tangible move is committed to the game.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CommitMode {
    /// The move applies as soon as the marker is placed on its target
    /// square (casual play).
    #[default]
    OnPlace,
    /// The move only applies after the moving player places the marker on
    /// their `btn-*` confirm zone - the physical clock press
    /// (tournament-style play, allows in-air corrections).
    OnConfirmZone,
}

impl HasL10nKey for CommitMode {
    fn l10n_key(&self) -> &str {
        match self {
            Self::OnPlace => "setup-commit-place",
            Self::OnConfirmZone => "setup-commit-zone",
        }
    }
}
