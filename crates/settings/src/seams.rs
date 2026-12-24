//! The CodeSeams of ShackSettings: its ports, the attributes the shack binds, its files, its
//! timers and its random source.

use crate::audio::{RadioPlace, ReadAudioEndpoints};
use crate::country::CountryFileQuery;
use crate::most_wanted::MostWantedQuery;
use crate::neighbours::HamlibRig;
use crate::port::{SettingsAnswer, SettingsConnection};
use crate::storage::{KeepStep, KeepingId, KeptPartKind, KeptRead, NamedDirectory};
use crate::strategy::OperatingStrategy;

/// ShackSettings::settingsPort, its out items.
pub trait SettingsPortSeam {
    /// SettingsPort::settingsTaken, settingsRefused or settingsFailed, to the part at the
    /// other end of the connection the request came over.
    fn answer(&mut self, connection: SettingsConnection, answer: SettingsAnswer);
}

/// The attributes of ShackSettings the shack binds (WsjtRustShack::Shack, the binds of settings).
pub trait ShackSeam {
    /// ShackSettings::autoOnAtStations.
    fn auto_on_at_stations(&self) -> Vec<bool>;
    /// ShackSettings::qsoActiveAtStations.
    fn qso_active_at_stations(&self) -> Vec<bool>;
    /// ShackSettings::onAirAtStations.
    fn on_air_at_stations(&self) -> Vec<bool>;
    /// ShackSettings::tuneOnAtStations.
    fn tune_on_at_stations(&self) -> Vec<bool>;
    /// ShackSettings::slicesOffered.
    fn slices_offered(&self) -> i64;
    /// ShackSettings::hamlibRigs, in Hamlib's order.
    fn hamlib_rigs(&self) -> Vec<HamlibRig>;
    /// ShackSettings::radioPlace.
    fn radio_place(&self) -> Option<RadioPlace>;
    /// ShackSettings::selectedStrategies: one of each station, also while a contest is
    /// selected.
    fn selected_strategies(&self) -> Vec<OperatingStrategy>;
}

/// The attributes of ShackSettings that ShackSeam reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShackAttribute {
    /// ShackSettings::autoOnAtStations.
    AutoOnAtStations,
    /// ShackSettings::qsoActiveAtStations.
    QsoActiveAtStations,
    /// ShackSettings::onAirAtStations.
    OnAirAtStations,
    /// ShackSettings::tuneOnAtStations.
    TuneOnAtStations,
    /// ShackSettings::slicesOffered.
    SlicesOffered,
    /// ShackSettings::hamlibRigs.
    HamlibRigs,
    /// ShackSettings::radioPlace.
    RadioPlace,
    /// ShackSettings::selectedStrategies.
    SelectedStrategies,
}

/// ShackSettings::shackTimePort (~WsjtRustShackTime::ShackTimePort).
pub trait ShackTimeSeam {
    /// ShackTimePort::currentTimeMs, ms of UTC.
    fn current_time_ms(&self) -> i64;
}

/// ShackSettings::pcAudioPort (PCAudioPort), its out item.
pub trait PcAudioSeam {
    /// PCAudioPort::readAudioEndpoints.
    fn read_audio_endpoints(&mut self, read: ReadAudioEndpoints);
}

/// ShackSettings::mostWantedListPort (MostWantedListPort), its out item.
pub trait MostWantedListSeam {
    /// MostWantedListPort::mostWantedQuery.
    fn most_wanted_query(&mut self, query: MostWantedQuery);
}

/// ShackSettings::countryFilePort (CountryFilePort), its out item.
pub trait CountryFileSeam {
    /// CountryFilePort::countryFileQuery.
    fn country_file_query(&mut self, query: CountryFileQuery);
}

/// The files of the settings: the small file in the dataDirectory that names
/// settingsDirectory, and the parts kept in a directory ('CL-005-01').
pub trait StorageSeam {
    /// What the small file in the dataDirectory names.
    fn named_directory(&self) -> NamedDirectory;
    /// Whether a directory holds settings; absent: the dataDirectory. Where that cannot
    /// be told, the keeping that names the directory fails.
    fn holds_settings(&self, directory: Option<&str>) -> bool;
    /// The absolute path of a directory, which the question for new settings names ('CL-005-24');
    /// absent: the dataDirectory. A filler over no real directories has none, and then the
    /// settings ask nothing.
    fn absolute_path(&self, _directory: Option<&str>) -> Option<String> {
        None
    }
    /// A kept part as a directory holds it; absent: the dataDirectory.
    fn read(&self, directory: Option<&str>, part: KeptPartKind) -> KeptRead;
    /// Begins a keeping; its end comes to ShackSettings::kept with the same identity. Until
    /// then a read finds the parts as they were.
    fn keep(&mut self, keeping: KeepingId, step: KeepStep);
}

/// The identity of one timer of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimerId(pub u64);

/// The timers of the settings: how long an open read or fetch waits for its answer.
pub trait TimerSeam {
    /// Starts a timer; ShackSettings::timer_elapsed gets its identity once `after_seconds`
    /// have passed.
    fn start_timer(&mut self, timer: TimerId, after_seconds: i64);
}

/// The PC's random source, from which shackId is drawn ('CL-005-01').
pub trait RandomSeam {
    /// A number drawn at random, every value equally likely.
    fn random_u32(&mut self) -> u32;
}
