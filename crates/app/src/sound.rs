//! Game sound effects on the shared rodio mixer.
//!
//! Each [`SoundEffect`] resolves to a [`Sound`] - the `*.toml`
//! scores under `assets/sounds/` are embedded via `include_bytes!`
//! and decode through `Sound::load`, so authored overrides can
//! drop in from an assets dir later without a rebuild. Everything
//! fails soft: no device - `play` stays silent.

use crate::sound_effect::SoundEffect;
use smearor_commons_audio::AudioSink;
use smearor_commons_audio::Gain;
use smearor_commons_audio::Sound;
use std::cell::Cell;

/// The embedded score specs - `Sound::load` resolves stems like
/// `"move"` to `move.toml` (specs) or `move.ogg` (samples M3).
const EMBEDDED: &[(&str, &[u8])] = &[
    ("move.toml", include_bytes!("../assets/sounds/move.toml")),
    ("capture.toml", include_bytes!("../assets/sounds/capture.toml")),
    ("check.toml", include_bytes!("../assets/sounds/check.toml")),
    ("end.toml", include_bytes!("../assets/sounds/end.toml")),
];

/// The table's sound player - one always-open [`AudioSink`] every
/// effect queues onto.
pub struct SoundPlayer {
    /// The shared mixer stream - `None` when no device opened.
    sink: Option<AudioSink>,
    /// The loaded effects, indexed by `SoundEffect as usize`.
    sounds: [Option<Sound>; 4],
    /// Whether sound is enabled.
    enabled: Cell<bool>,
}

impl SoundPlayer {
    /// Opens the default sink (with the keep-alive hum), loads the
    /// embedded specs and honors the settings flag.
    pub fn new(enabled: bool) -> Self {
        let stem = |effect: SoundEffect| effect.to_string();
        Self {
            sink: AudioSink::open(),
            sounds: std::array::from_fn(|index| {
                let effect = [SoundEffect::Move, SoundEffect::Capture, SoundEffect::Check, SoundEffect::End][index];
                Sound::load(None, &stem(effect), EMBEDDED)
            }),
            enabled: Cell::new(enabled),
        }
    }

    /// Toggles playback (sound is a global app setting, live-applied).
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
    }

    /// Plays `effect`'s voice on the shared stream.
    pub fn play(&self, effect: SoundEffect) {
        let Some(sink) = &self.sink else { return };
        if !self.enabled.get() {
            return;
        }
        if let Some(sound) = &self.sounds[effect as usize] {
            sound.play(sink, Gain::ONE);
        }
    }
}
