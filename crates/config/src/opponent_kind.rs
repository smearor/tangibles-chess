use serde::Deserialize;
use serde::Serialize;
use smearor_commons_i18n::HasL10nKey;

/// Who controls one side of the board.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OpponentKind {
    /// A human at the table.
    #[default]
    Human,
    /// An external UCI chess engine subprocess.
    Engine,
    /// An external agent driving its moves over the MCP endpoint -
    /// the controller never computes or requests a move for this
    /// side (like `Human`, but the moves arrive via `make_move`).
    Agent,
}

impl HasL10nKey for OpponentKind {
    fn l10n_key(&self) -> &str {
        match self {
            Self::Human => "setup-human",
            Self::Engine => "setup-engine",
            Self::Agent => "setup-agent",
        }
    }
}
