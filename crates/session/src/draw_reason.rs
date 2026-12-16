use serde::Deserialize;
use serde::Serialize;
use smearor_commons_i18n::HasL10nKey;

/// A rule-based reason a game may end in a draw.
///
/// `Claimable` reasons end the game when a player claims them; `Automatic`
/// reasons apply immediately (FIDE article 9.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DrawReason {
    /// The same position occurred three times (claimable).
    ThreefoldRepetition,
    /// Fifty consecutive moves without pawn move or capture (claimable).
    FiftyMoves,
    /// The same position occurred five times (automatic).
    FivefoldRepetition,
    /// Seventy-five moves without pawn move or capture (automatic).
    SeventyFiveMoves,
    /// Neither side can possibly checkmate (automatic).
    InsufficientMaterial,
    /// Both players agreed.
    Agreement,
    /// The side to move has no legal move and is not in check.
    Stalemate,
}

impl HasL10nKey for DrawReason {
    fn l10n_key(&self) -> &str {
        match self {
            Self::Stalemate => "game-draw-stalemate",
            Self::InsufficientMaterial => "game-draw-insufficient",
            Self::ThreefoldRepetition => "game-draw-threefold",
            Self::FivefoldRepetition => "game-draw-fivefold",
            Self::FiftyMoves => "game-draw-fifty-moves",
            Self::SeventyFiveMoves => "game-draw-seventy-five-moves",
            Self::Agreement => "game-draw-agreement",
        }
    }
}
