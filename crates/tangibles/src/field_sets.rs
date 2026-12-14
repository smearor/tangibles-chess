use tangible_objects_model::FieldSet;

/// The two field sets the controller registers with the daemon.
///
/// The roles differ in their failure semantics: `board` is required
/// (the game logic depends on suppression), `touch` is best-effort.
pub struct FieldSets {
    /// The suppress set covering the board and zones (`chess`).
    pub board: FieldSet,
    /// The fullscreen passthrough set (`chess-touch`) - without it
    /// taps outside the chess fields keep their one-frame
    /// withholding, nothing else breaks.
    pub touch: FieldSet,
}
