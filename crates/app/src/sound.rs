//! Game sound effects on the shared rodio mixer.
//!
//! Synthesized [`Tone`] cues voice the effects until the M3 sample
//! assets land - `Cue::load` then slots embedded samples plus file
//! overrides in, same as the sibling tables. Everything fails
//! soft: no device - `play` stays silent.

use crate::sound_effect::SoundEffect;
use rodio::Source;
use smearor_commons_audio::AudioSink;
use smearor_commons_audio::Hertz;
use smearor_commons_audio::Tone;
use std::cell::Cell;

/// Milliseconds shorthand for the cue constructors.
fn ms(millis: f64) -> std::time::Duration {
    std::time::Duration::from_secs_f64(millis / 1000.0)
}

/// The table's sound player - one always-open [`AudioSink`] every
/// effect queues onto.
pub struct SoundPlayer {
    /// The shared mixer stream - `None` when no device opened.
    sink: Option<AudioSink>,
    /// Whether sound is enabled.
    enabled: Cell<bool>,
}

impl SoundPlayer {
    /// Opens the default sink (with the keep-alive hum) honoring
    /// the settings flag.
    pub fn new(enabled: bool) -> Self {
        Self {
            sink: AudioSink::open(),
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
        match effect {
            SoundEffect::Move => sink.mixer().add(Tone::new(Hertz::new(220.0), ms(45.0), ms(40.0)).amplify(0.5)),
            SoundEffect::Capture => sink.mixer().add(Tone::chip(Hertz::new(160.0), ms(60.0), ms(50.0), 4.0).amplify(0.6)),
            SoundEffect::Check => sink.mixer().add(
                Tone::new(Hertz::new(880.0), ms(55.0), ms(45.0))
                    .mix(Tone::new(Hertz::new(880.0), ms(55.0), ms(45.0)).delayed(ms(110.0)))
                    .amplify(0.5),
            ),
            SoundEffect::End => sink.mixer().add(
                Tone::new(Hertz::new(659.0), ms(90.0), ms(60.0))
                    .mix(Tone::new(Hertz::new(880.0), ms(90.0), ms(60.0)).delayed(ms(100.0)))
                    .mix(Tone::new(Hertz::new(988.0), ms(140.0), ms(60.0)).delayed(ms(200.0)))
                    .amplify(0.45),
            ),
        }
    }
}
