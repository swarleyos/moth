//! Plays one sound file at a time.

use std::{
    fs::File,
    io::BufReader,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use lofty::{
    file::{AudioFile, TaggedFileExt},
    probe::Probe,
    tag::Accessor,
};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, cpal::ErrorKind, source::EmptyCallback};
use serde::Serialize;

/// What a file says about itself.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Track {
    /// Tells this playback apart from the ones before and after it.
    pub number: u64,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    /// Seconds.
    duration: Option<f64>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Status {
    state: State,
    /// Seconds from the start.
    position: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Playing,
    Paused,
    Stopped,
}

/// The sound device is opened for the first track, and closed with the player.
pub struct Player {
    device: Option<Device>,
    current: Option<rodio::Player>,
    volume: f32,
    /// The number of the current track, so that an older one cannot report its end.
    number: Arc<AtomicU64>,
}

struct Device {
    sink: MixerDeviceSink,
    /// Set when it stops working, such as when headphones are unplugged.
    lost: Arc<AtomicBool>,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            device: None,
            current: None,
            volume: 1.0,
            number: Arc::default(),
        }
    }
}

impl Player {
    /// Whatever was playing stops, also if this file cannot be played.
    /// `ended` gets the track's number when it has played to its end.
    pub fn play(
        &mut self,
        path: &Path,
        ended: impl Fn(u64) + Send + 'static,
    ) -> Result<Track, String> {
        self.stop();
        let file = File::open(path).map_err(|e| e.to_string())?;
        let bytes = file.metadata().map_err(|e| e.to_string())?.len();
        let kind = path.extension().unwrap_or_default().to_string_lossy();
        let sound = Decoder::builder()
            .with_data(BufReader::new(file))
            .with_byte_len(bytes)
            .with_seekable(true)
            .with_hint(&kind.to_lowercase())
            .build()
            .map_err(|e| format!("this file cannot be played: {e}"))?;

        let number = self.number.load(Ordering::SeqCst);
        let player = rodio::Player::connect_new(self.device()?.sink.mixer());
        player.set_volume(self.volume);
        player.append(sound);
        let latest = self.number.clone();
        player.append(EmptyCallback::new(Box::new(move || {
            if latest.load(Ordering::SeqCst) == number {
                ended(number);
            }
        })));
        self.current = Some(player);
        Ok(Track {
            number,
            ..read_tags(path)
        })
    }

    pub fn pause(&self) {
        if let Some(player) = &self.current {
            player.pause();
        }
    }

    pub fn resume(&self) {
        if let Some(player) = &self.current {
            player.play();
        }
    }

    pub fn stop(&mut self) {
        self.number.fetch_add(1, Ordering::SeqCst);
        self.current = None;
    }

    pub fn seek(&self, seconds: f64) -> Result<(), String> {
        let to = Duration::try_from_secs_f64(seconds).map_err(|e| e.to_string())?;
        match &self.current {
            Some(player) => player
                .try_seek(to)
                .map_err(|e| format!("could not move there: {e}")),
            None => Ok(()),
        }
    }

    /// From 0 to 1.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if let Some(player) = &self.current {
            player.set_volume(self.volume);
        }
    }

    pub fn status(&self) -> Status {
        match &self.current {
            Some(player) if !player.empty() && self.device.as_ref().is_some_and(Device::works) => {
                Status {
                    state: if player.is_paused() {
                        State::Paused
                    } else {
                        State::Playing
                    },
                    position: player.get_pos().as_secs_f64(),
                }
            }
            _ => Status {
                state: State::Stopped,
                position: 0.0,
            },
        }
    }

    fn device(&mut self) -> Result<&Device, String> {
        let device = match self.device.take().filter(Device::works) {
            Some(device) => device,
            None => Device::open()?,
        };
        Ok(self.device.insert(device))
    }
}

impl Device {
    fn works(&self) -> bool {
        !self.lost.load(Ordering::SeqCst)
    }

    fn open() -> Result<Self, String> {
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        let mut sink = DeviceSinkBuilder::from_default_device()
            .and_then(|builder| {
                builder
                    .with_error_callback(move |error: rodio::cpal::Error| {
                        // Sound goes on after these.
                        let passing = matches!(
                            error.kind(),
                            ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied | ErrorKind::Xrun
                        );
                        if !passing {
                            tracing::warn!(%error, "sound device lost");
                            flag.store(true, Ordering::SeqCst);
                        }
                    })
                    .open_stream()
            })
            .map_err(|e| format!("no sound device can be used: {e}"))?;
        sink.log_on_drop(false);
        Ok(Self { sink, lost })
    }
}

/// Files without readable tags still play, so problems here do not matter.
fn read_tags(path: &Path) -> Track {
    let file = Probe::open(path)
        .ok()
        .and_then(|probe| probe.guess_file_type().ok())
        .and_then(|probe| probe.read().ok());
    let Some(file) = file else {
        return Track::default();
    };
    let duration = file.properties().duration().as_secs_f64();
    let tag = file.primary_tag().or_else(|| file.first_tag());
    let clean = |text: Option<std::borrow::Cow<str>>| {
        let text: String = text?.trim().chars().take(300).collect();
        (!text.is_empty()).then_some(text)
    };
    Track {
        number: 0,
        title: clean(tag.and_then(|tag| tag.title())),
        artist: clean(tag.and_then(|tag| tag.artist())),
        album: clean(tag.and_then(|tag| tag.album())),
        duration: (duration > 0.0).then_some(duration),
    }
}
