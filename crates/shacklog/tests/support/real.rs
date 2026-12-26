//! The real ShackSettings and the real ShackTime for the tests of the parts that read them, the
//! shack log, the QSO and Receive: what stands in for the PC and for the other parts the settings
//! need. Each of these parts' tests connects its part with them as docs/sysml/shack/Shack.sysml
//! does.
//!
//! Safety: the settings start with udpTargets 127.0.0.1:2237; `start` empties them in the
//! operator's first save, before the part of the test starts, and stops as inconclusive where they
//! are not empty then.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;

use wsjt_rust_settings as st;
use wsjt_rust_shacktime as sh;

type Queue<T> = Rc<RefCell<VecDeque<T>>>;

/// A time in ms that the test moves, read from any thread.
#[derive(Clone)]
pub struct SharedMs(Arc<AtomicI64>);

impl SharedMs {
    pub fn new(ms: i64) -> SharedMs {
        SharedMs(Arc::new(AtomicI64::new(ms)))
    }
    pub fn get(&self) -> i64 {
        self.0.load(SeqCst)
    }
    pub fn set(&self, ms: i64) {
        self.0.store(ms, SeqCst);
    }
}

/// The files of the settings, the settingsDirectory the test's folder: only the operating
/// strategies are kept, with none of the operator's, so every value is that of new settings; and
/// each keeping ends Kept.
#[derive(Clone)]
struct Files {
    directory: String,
    keepings: Queue<st::KeepingId>,
}

impl st::StorageSeam for Files {
    fn named_directory(&self) -> st::NamedDirectory {
        st::NamedDirectory::Named {
            directory: self.directory.clone(),
            readable: true,
        }
    }
    fn holds_settings(&self, _: Option<&str>) -> bool {
        true
    }
    fn absolute_path(&self, directory: Option<&str>) -> String {
        directory.unwrap_or(&self.directory).to_owned()
    }
    fn read(&self, _: Option<&str>, part: st::KeptPartKind) -> st::KeptRead {
        match part {
            st::KeptPartKind::OperatingStrategies => {
                st::KeptRead::Read(st::KeptPart::OperatingStrategies {
                    strategies: Vec::new(),
                    strategies_revision: 0,
                })
            }
            _ => st::KeptRead::Absent,
        }
    }
    fn keep(&mut self, keeping: st::KeepingId, _: st::KeepStep) {
        self.keepings.borrow_mut().push_back(keeping);
    }
}

/// The shack time a test gives the settings.
pub trait GivesShackTime {
    fn now_ms(&self) -> i64;
}

impl GivesShackTime for Rc<RefCell<sh::ShackTime>> {
    fn now_ms(&self) -> i64 {
        self.borrow().read_shack_time().0
    }
}

impl GivesShackTime for Rc<dyn Fn() -> i64> {
    fn now_ms(&self) -> i64 {
        self()
    }
}

/// The shack time as the settings read it.
struct SettingsClock<T>(T);

impl<T: GivesShackTime> st::ShackTimeSeam for SettingsClock<T> {
    fn current_time_ms(&self) -> i64 {
        self.0.now_ms()
    }
}

/// The shack as the settings see it: one station, at rest.
struct ShackOfSettings;

impl st::ShackSeam for ShackOfSettings {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
    fn qso_active_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
    fn on_air_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
    fn tune_on_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
    fn slices_offered(&self) -> i64 {
        1
    }
    fn hamlib_rigs(&self) -> Vec<st::HamlibRig> {
        Vec::new()
    }
    fn radio_place(&self) -> Option<st::RadioPlace> {
        None
    }
    fn selected_strategies(&self) -> Vec<st::OperatingStrategy> {
        Vec::new()
    }
}

/// The settings' answers, their reads of the PC's audio, and what they ask of outside things.
#[derive(Clone, Default)]
struct Outside {
    answers: Rc<RefCell<Vec<st::SettingsAnswer>>>,
    reads: Queue<st::ReadId>,
}

impl st::SettingsPortSeam for Outside {
    fn answer(&mut self, _: st::SettingsConnection, answer: st::SettingsAnswer) {
        self.answers.borrow_mut().push(answer);
    }
}

impl st::PcAudioSeam for Outside {
    fn read_audio_endpoints(&mut self, read: st::ReadAudioEndpoints) {
        self.reads.borrow_mut().push_back(read.read);
    }
}

impl st::MostWantedListSeam for Outside {
    fn most_wanted_query(&mut self, _: st::MostWantedQuery) {
        panic!("no test asks for the list");
    }
}

impl st::CountryFileSeam for Outside {
    fn country_file_query(&mut self, _: st::CountryFileQuery) {
        panic!("no test asks for the file");
    }
}

impl st::TimerSeam for Outside {
    fn start_timer(&mut self, _: st::TimerId, _: i64) {}
}

impl st::RandomSeam for Outside {
    fn random_u32(&mut self) -> u32 {
        0x0123_4567
    }
}

/// The PC clock's time of day, which the test steps.
struct PcClock(SharedMs);

impl sh::PcTimeSeam for PcClock {
    fn time_of_day(&self) -> sh::TimeOfDayMs {
        sh::TimeOfDayMs(self.0.get())
    }
}

/// The real ShackTime on a PC clock that reads `clock`.
pub fn shack_time(clock: SharedMs) -> Rc<RefCell<sh::ShackTime>> {
    Rc::new(RefCell::new(sh::ShackTime::new(sh::ShackTimeSeams {
        pc_time: Box::new(PcClock(clock)),
    })))
}

/// The real settings, and the operator at them.
pub struct RealSettings {
    part: RefCell<st::ShackSettings>,
    keepings: Queue<st::KeepingId>,
    outside: Outside,
}

impl RealSettings {
    /// A start of the shack with the settingsDirectory `directory` and the values of new settings;
    /// then the operator empties udpTargets and gives his values.
    pub fn start(
        shack_time: impl GivesShackTime + 'static,
        directory: &Path,
        values: Vec<st::SettingChange>,
    ) -> Rc<RealSettings> {
        let outside = Outside::default();
        let files = Files {
            directory: directory.to_string_lossy().into_owned(),
            keepings: Queue::default(),
        };
        let part = st::ShackSettings::new(st::SettingsSeams {
            settings_port: Box::new(outside.clone()),
            shack: Box::new(ShackOfSettings),
            shack_time: Box::new(SettingsClock(shack_time)),
            pc_audio: Box::new(outside.clone()),
            most_wanted_list: Box::new(outside.clone()),
            country_file: Box::new(outside.clone()),
            storage: Box::new(files.clone()),
            timer: Box::new(outside.clone()),
            random: Box::new(outside.clone()),
        });
        let settings = Rc::new(RealSettings {
            part: RefCell::new(part),
            keepings: files.keepings,
            outside,
        });
        let read = settings.outside.reads.borrow_mut().pop_front();
        settings
            .part
            .borrow_mut()
            .audio_endpoints_reading(st::AudioEndpointsReading {
                read: read.expect("the read at the start"),
                endpoints: Vec::new(),
                failed: false,
            });
        let mut first = vec![st::SettingChange::UdpTargets(Vec::new())];
        first.extend(values);
        settings.save(first);
        if !settings.values(|v| v.udp_targets.is_empty()) {
            panic!("inconclusive: the real settings keep UDPTargets the test did not name");
        }
        settings
    }

    /// The operator's SaveShack in the ShackUI, which the settings take.
    pub fn save(&self, changes: Vec<st::SettingChange>) {
        let expected_revision = Some(self.values(|v| v.revision));
        let request = st::SettingsRequest::SaveShack(st::SaveShack {
            expected_revision,
            changes,
        });
        self.ask(st::SettingsConnection::ShackSettingsUI, request);
    }

    /// The operator selects a contest for the shack in a StationUI, which the settings take.
    pub fn select_contest(&self, id: &str) {
        self.select(Some(id.into()));
    }

    /// The operator ends the selection of the contest, which the settings take.
    pub fn end_contest(&self) {
        self.select(None);
    }

    fn select(&self, contest_id: Option<String>) {
        let request = st::SettingsRequest::SelectContest(st::SelectContest { contest_id });
        self.ask(
            st::SettingsConnection::SettingsUI(st::StationLetter::A),
            request,
        );
    }

    fn ask(&self, connection: st::SettingsConnection, request: st::SettingsRequest) {
        let mut part = self.part.borrow_mut();
        part.request(connection, request);
        loop {
            let keeping = self.keepings.borrow_mut().pop_front();
            let Some(keeping) = keeping else { break };
            part.kept(keeping, st::KeepOutcome::Kept);
        }
        let answer = self.outside.answers.borrow_mut().pop();
        assert!(
            matches!(answer, Some(st::SettingsAnswer::Taken(_))),
            "{answer:?}"
        );
    }

    pub fn values<T>(&self, of: impl FnOnce(&st::SettingsValues) -> T) -> T {
        of(self.part.borrow().values())
    }
}
