use smearor_commons_color::palette_definition;
use smearor_commons_i18n::HasL10nKey;

palette_definition! {
    /// Visual theme of the board material.
    ///
    /// Themes carry the artistic direction of the app (noble, rustic) - the
    /// board is rendered as material (wood inlay, slate, felt) rather than
    /// plain UI chrome.
    #[derive(Default)]
    pub enum BoardTheme {
        /// Classic walnut/maple wood inlay.
        #[default]
        WalnutMaple => "walnut-maple",
        /// Dark modern slate.
        Slate => "slate",
        /// Tournament felt green.
        TournamentGreen => "tournament-green",
        /// Pale and dark marble stone.
        Marble => "marble"
    }
}

impl HasL10nKey for BoardTheme {
    fn l10n_key(&self) -> &str {
        match self {
            Self::WalnutMaple => "setup-theme-walnut",
            Self::Slate => "setup-theme-slate",
            Self::TournamentGreen => "setup-theme-felt",
            Self::Marble => "setup-theme-marble",
        }
    }
}
