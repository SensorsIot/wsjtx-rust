//! The one list of what crosses WsjtRustUI::UIPort of each UI, with the name of each ('CL-003-08').
//!
//! Each row is one act, value or item: its name, then its type. The name is its feature's in snake
//! case, and nothing else writes it: the routes of the operator link, the names on the socket and
//! the enumerations of the agent link's tools come from `ALL` and `as_str` of these lists.
//!
//! What the ports carry and the lists leave out ('CL-003-08'): countryFileInUse, of which
//! countryFileStatus tells; radioList, which goes only as the answer to `GET /shack/radio_list`;
//! the values no UI shows (shackId, catPlace, keptAudioDrives, keptTuneLevels, keptTxPowers,
//! keptCommonAudioDrive and stationRecords); NewSource, which the count `source` stands for
//! (SourcedItem); WantedWorked, which is ranking's; and SelectContest at the ShackUI, since only a
//! StationUI gives it ('CL-005-07').
//!
//! One row is no feature of a port: rx_frequency_emptied, by which an open page follows the StationUI
//! at a change of band ('CL-003-08', 'CL-057-04'). It stands under `to_open_pages`, which `ALL` and
//! `from_link` leave out, so that the agent link offers no view of it.

use crate::neighbours::{
    OperatingModeRefused, SetLogFields, SetOperatingMode, SetOperatingStrategy, SetSpecialActivity,
    StrategySelectionRefused,
};
use crate::port::{
    EmergencyHaltRequest, MostWantedListDate, OffReason, SetAuto, ShackCloseAnswer, StationChosen,
    TransmitCondition,
};
use wsjt_rust_auto::{DropNextStation, NextStation, WaitReason};
use wsjt_rust_bandpicture::{DecodedMessage, FeedCondition, OtherStationHearing, SpotReceiver};
use wsjt_rust_qso::{
    FoxVerificationResult, HaltQSO, LeaveCount, Leaving, Message, MoveToFreeSlot, MoveToRxOffset,
    NoFreeSlot, QSOInLogAlready, SetTxOffset, StartCQ, StartRefused, TxChoice,
};
use wsjt_rust_radiocontroller::{
    AttenuatorRefusal, AudioCondition, BandOffer, BandRefusal, ChooseBand, HaltCause, LevelMode,
    LevelResult, LevelWarning, MeterReadings, RadioAbility, RadioNotReady, SetAttenuator,
    SetAudioDrive, SetTxPower, SliceLostAnswer,
};
use wsjt_rust_ranking::{
    ClearIgnoreList, ClearOperatorAlerts, IgnoreCommand, OperatorAlertEntry, RankedList,
    RankedMessage, RankingRefused, RetryPause,
};
use wsjt_rust_receive::{DetailedSpectrumRow, FreeSlotStatus, LevelMark, SetRxOffset, SpectrumRow};
use wsjt_rust_settings::{
    Activity, AudioEndpointEntry, AudioEndpointFailure, BandLevel, BandPower, CabrilloHeader,
    Contest, Continent, CountryFileStatus, CreateEntry, CreateSettings, DecodeDepth, DeleteEntry,
    DisplaySettings, ListAudioEndpoints, LoTWStationLocation, OperatingMode, OperatingStrategy,
    RadioChoice, ReplaceContestFile, ResetFrequencies, RunDirectory, SaveShack, SavedPart,
    SelectContest, SelectionEnd, SettingsFailed, SettingsQuestion, SettingsRefused, SettingsTaken,
    SplitOperation, StationLetter, StationUIPlace, UDPTarget, UpdateCountryFile, UpdateEntry,
    UpdateMostWanted, UseShippedContests, WantedEntry, WorkingFrequency,
};
use wsjt_rust_shacklog::{
    ADIFFile, CabrilloFile, CabrilloRefused, DXCallGiven, ExportCabrillo, ExportLog, ImportRefused,
    ImportResult, LoTWNotSigned, LoTWNotSignedQSO, LoTWUploadFailure, LogAgain, LogAgainAnswer,
    LogFileRead, LogImport, LogQSO, LogWithoutStationLocation, QSOKept, UDPTargetCondition,
};
use wsjt_rust_shacktime::{CurrentTimeMs, ShackTimeCondition};
use wsjt_rust_transmit::{FindLevel, SetTune, TransmissionRefusal, TransmitterRefusal};

/// The rows of Rx Frequency given before it are gone, since the station has come to another band
/// ('CL-057-04'). An item and no value, since a value reaches an open page later than the items: the
/// page would take away rows of the new band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RxFrequencyEmptied;

/// Which of WsjtRustShack::LinkLimits holds for the body of an act.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BodyLimit {
    /// controlBytes.
    Control,
    /// settingsBytes: a request to the settings, and a log_import.
    Settings,
    /// uploadBytesMax: a ReplaceContestFile, which has its file in it.
    Upload,
}

/// Declares a list: the enum of what crosses, the enum of its names, and the way between them. A row
/// under `to_open_pages` only tells an open page something, and nothing can be asked for by its name.
macro_rules! flows {
    (
        $(#[$of_kind:meta])* $kind:ident,
        $(#[$of_names:meta])* $names:ident {
            $($name:ident => $variant:ident($type:ty),)+
        }
        $(to_open_pages {
            $($told_name:ident => $told:ident($told_type:ty),)+
        })?
    ) => {
        $(#[$of_kind])*
        #[derive(Debug, Clone, PartialEq)]
        pub enum $kind {
            $(#[doc = concat!("`", stringify!($name), "`.")] $variant($type),)+
            $($(#[doc = concat!("`", stringify!($told_name), "`.")] $told($told_type),)+)?
        }

        $(#[$of_names])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $names {
            $(#[doc = concat!("`", stringify!($name), "`.")] $variant,)+
            $($(#[doc = concat!("`", stringify!($told_name), "`.")] $told,)+)?
        }

        impl $kind {
            /// The name it goes under.
            pub const fn name(&self) -> $names {
                match self {
                    $(Self::$variant(_) => $names::$variant,)+
                    $($(Self::$told(_) => $names::$told,)+)?
                }
            }
        }

        impl $names {
            /// Every name in the order of the list, without those under `to_open_pages`.
            pub const ALL: &'static [$names] = &[$($names::$variant,)+];

            /// The name as the links write it.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($name),)+
                    $($(Self::$told => stringify!($told_name),)+)?
                }
            }

            /// The name a link read, matched exactly.
            pub fn from_link(text: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|name| name.as_str() == text)
            }
        }
    };
}

flows! {
    /// An act in the ShackUI: an item a port of WsjtRustUI::ShackUI gives its owner.
    ShackAct,
    /// The names of ShackAct.
    ShackActName {
        emergency_halt_request => EmergencyHaltRequest(EmergencyHaltRequest),
        shack_close_answer => ShackCloseAnswer(ShackCloseAnswer),
        set_audio_drive => SetAudioDrive(SetAudioDrive),
        set_tx_power => SetTxPower(SetTxPower),
        slice_lost_answer => SliceLostAnswer(SliceLostAnswer),
        export_cabrillo => ExportCabrillo(ExportCabrillo),
        export_log => ExportLog(ExportLog),
        log_import => LogImport(LogImport),
        list_audio_endpoints => ListAudioEndpoints(ListAudioEndpoints),
        create_settings => CreateSettings(CreateSettings),
        save_shack => SaveShack(SaveShack),
        create_entry => CreateEntry(Box<CreateEntry>),
        update_entry => UpdateEntry(Box<UpdateEntry>),
        delete_entry => DeleteEntry(DeleteEntry),
        reset_frequencies => ResetFrequencies(ResetFrequencies),
        replace_contest_file => ReplaceContestFile(ReplaceContestFile),
        use_shipped_contests => UseShippedContests(UseShippedContests),
        update_most_wanted => UpdateMostWanted(UpdateMostWanted),
        update_country_file => UpdateCountryFile(UpdateCountryFile),
    }
}

flows! {
    /// An act in a StationUI: an item a port of one of its parts gives its owner.
    StationAct,
    /// The names of StationAct.
    StationActName {
        ignore_command => IgnoreCommand(IgnoreCommand),
        clear_ignore_list => ClearIgnoreList(ClearIgnoreList),
        clear_operator_alerts => ClearOperatorAlerts(ClearOperatorAlerts),
        station_chosen => StationChosen(StationChosen),
        dx_call_given => DxCallGiven(DXCallGiven),
        set_rx_offset => SetRxOffset(SetRxOffset),
        set_tx_offset => SetTxOffset(SetTxOffset),
        move_to_free_slot => MoveToFreeSlot(MoveToFreeSlot),
        move_to_rx_offset => MoveToRxOffset(MoveToRxOffset),
        halt_qso => HaltQso(HaltQSO),
        set_operating_mode => SetOperatingMode(SetOperatingMode),
        set_operating_strategy => SetOperatingStrategy(SetOperatingStrategy),
        set_special_activity => SetSpecialActivity(SetSpecialActivity),
        set_log_fields => SetLogFields(SetLogFields),
        set_tune => SetTune(SetTune),
        find_level => FindLevel(FindLevel),
        emergency_halt_request => EmergencyHaltRequest(EmergencyHaltRequest),
        start_cq => StartCq(StartCQ),
        set_auto => SetAuto(SetAuto),
        drop_next_station => DropNextStation(DropNextStation),
        log_again => LogAgain(LogAgain),
        save_shack => SaveShack(SaveShack),
        create_entry => CreateEntry(Box<CreateEntry>),
        delete_entry => DeleteEntry(DeleteEntry),
        select_contest => SelectContest(SelectContest),
        choose_band => ChooseBand(ChooseBand),
        set_attenuator => SetAttenuator(SetAttenuator),
    }
}

flows! {
    /// A value of the ShackUI: an attribute one of its ports takes from its owner. An attribute
    /// that can be absent is given absent too; a value not given yet is none of these.
    ShackValue,
    /// The names of ShackValue.
    ShackValueName {
        shack_closing => ShackClosing(bool),
        audio_drives => AudioDrives(Vec<BandLevel>),
        tone_level => ToneLevel(Option<i64>),
        tune_levels => TuneLevels(Vec<BandLevel>),
        tx_powers => TxPowers(Vec<BandPower>),
        level_mode => LevelMode(LevelMode),
        finding => Finding(bool),
        result => Result(Option<LevelResult>),
        meters => Meters(Option<MeterReadings>),
        warnings => Warnings(Vec<LevelWarning>),
        radio_not_ready => RadioNotReady(Vec<RadioNotReady>),
        retry_after_ms => RetryAfterMs(Option<i64>),
        radio_found => RadioFound(Option<RadioChoice>),
        radio_differs => RadioDiffers(bool),
        no_radio => NoRadio(bool),
        slices_offered => SlicesOffered(i64),
        attached_letters => AttachedLetters(Vec<String>),
        slices_lost => SlicesLost(Vec<StationLetter>),
        current_time_ms => CurrentTimeMs(CurrentTimeMs),
        time_condition => TimeCondition(ShackTimeCondition),
        lotw_upload_failures => LotwUploadFailures(Vec<LoTWUploadFailure>),
        logs_without_station_location => LogsWithoutStationLocation(Vec<LogWithoutStationLocation>),
        lotw_not_signed => LotwNotSigned(Vec<LoTWNotSigned>),
        lotw_not_signed_qs_os => LotwNotSignedQsos(Vec<LoTWNotSignedQSO>),
        log_file_read => LogFileRead(Option<LogFileRead>),
        unreadable_callsign_logs => UnreadableCallsignLogs(Vec<String>),
        not_logged_qs_os => NotLoggedQsos(Vec<LogQSO>),
        callsign => Callsign(String),
        grid_locator => GridLocator(String),
        operating_strategies => OperatingStrategies(Vec<OperatingStrategy>),
        contests => Contests(Vec<Contest>),
        selected_contest => SelectedContest(Box<Option<Contest>>),
        contest_selected_at => ContestSelectedAt(Option<String>),
        selection_end => SelectionEnd(Option<SelectionEnd>),
        working_frequencies => WorkingFrequencies(Vec<WorkingFrequency>),
        hold_tx => HoldTx(bool),
        fox_verification_url => FoxVerificationUrl(String),
        enable_ap => EnableAp(bool),
        decode_depth => DecodeDepth(DecodeDepth),
        super_fox_tolerance => SuperFoxTolerance(i64),
        split => Split(SplitOperation),
        remember_tune_level => RememberTuneLevel(bool),
        most_wanted_list_in_use => MostWantedListInUse(Option<MostWantedListDate>),
        wanted_list => WantedList(Vec<WantedEntry>),
        shack_continent => ShackContinent(Option<Continent>),
        cq_words => CqWords(Vec<String>),
        cabrillo_header => CabrilloHeader(Box<CabrilloHeader>),
        operator_callsign => OperatorCallsign(Option<String>),
        qso_comment => QsoComment(Option<String>),
        retain_qso_comment => RetainQsoComment(bool),
        retain_tx_power => RetainTxPower(bool),
        retain_propagation_mode => RetainPropagationMode(bool),
        radio => Radio(Option<RadioChoice>),
        slice_count => SliceCount(i64),
        gui_client => GuiClient(Option<String>),
        station_ui_places => StationUIPlaces(Vec<StationUIPlace>),
        station_ui_shown => StationUIShown(Option<String>),
        settings_directory => SettingsDirectory(Option<String>),
        run_directory => RunDirectory(RunDirectory),
        settings_question => SettingsQuestion(SettingsQuestion),
        question_directory => QuestionDirectory(Option<String>),
        display_settings => DisplaySettings(DisplaySettings),
        psk_spots_read => PskSpotsRead(bool),
        psk_spots_broker => PskSpotsBroker(Option<String>),
        reception_reports_sent => ReceptionReportsSent(bool),
        revision => Revision(i64),
        strategies_revision => StrategiesRevision(i64),
        wanted_list_revision => WantedListRevision(i64),
        unusable_saved => UnusableSaved(Vec<SavedPart>),
        most_wanted_attribution => MostWantedAttribution(String),
        country_file_status => CountryFileStatus(CountryFileStatus),
        input_audio_endpoint => InputAudioEndpoint(Option<String>),
        output_audio_endpoint => OutputAudioEndpoint(Option<String>),
        audio_endpoints => AudioEndpoints(Vec<AudioEndpointEntry>),
        audio_endpoint_failure => AudioEndpointFailure(Option<AudioEndpointFailure>),
        flex_radio_address => FlexRadioAddress(Option<String>),
        flex_discovery_address => FlexDiscoveryAddress(Option<String>),
        flex_register_port => FlexRegisterPort(Option<i64>),
        udp_targets => UdpTargets(Vec<UDPTarget>),
        tqsl_path => TqslPath(Option<String>),
        lotw_station_locations => LotwStationLocations(Vec<LoTWStationLocation>),
        web_bind => WebBind(String),
        web_origin => WebOrigin(Option<String>),
    }
}

flows! {
    /// A value of a StationUI: an attribute a port of one of its parts takes from its owner, or
    /// one the station binds. A value two parts read has one row, since it has one owner. The settings
    /// have none here: they are the shack's, and every StationUI reads them there.
    /// `fox_verification_result` has every result of the period Band Activity shows, in the order
    /// they came ('CL-057-03'), and is empty where there is none.
    StationValue,
    /// The names of StationValue.
    StationValueName {
        station_letter => StationLetter(StationLetter),
        operating_mode => OperatingMode(OperatingMode),
        band => Band(Option<String>),
        activity_in_force => ActivityInForce(Activity),
        auto_on => AutoOn(bool),
        off_reason => OffReason(Option<OffReason>),
        emergency_halt_cause => EmergencyHaltCause(Option<HaltCause>),
        transmit_condition => TransmitCondition(TransmitCondition),
        slice_live => SliceLive(bool),
        on_air => OnAir(bool),
        hound_verified => HoundVerified(bool),
        fox_verification_result => FoxVerificationResult(Vec<FoxVerificationResult>),
        message_to_send => MessageToSend(Option<String>),
        calls_cq => CallsCq(bool),
        other_callsign => OtherCallsign(Option<String>),
        busy_with => BusyWith(Option<String>),
        hound_limit_reached => HoundLimitReached(bool),
        selected_strategy => SelectedStrategy(Box<OperatingStrategy>),
        special_activity => SpecialActivity(Activity),
        qso_exchange => QsoExchange(Option<String>),
        tx_power => TxPower(Option<String>),
        propagation_mode => PropagationMode(Option<String>),
        ignore_list => IgnoreList(Vec<String>),
        own_continent => OwnContinent(Option<Continent>),
        operator_alert_history => OperatorAlertHistory(Vec<OperatorAlertEntry>),
        heard_by => HeardBy(Vec<String>),
        heard_by_count => HeardByCount(Option<usize>),
        heard_by_receivers => HeardByReceivers(Vec<SpotReceiver>),
        other_station_hearing => OtherStationHearing(Option<OtherStationHearing>),
        feed_condition => FeedCondition(FeedCondition),
        reception_report_lost => ReceptionReportLost(bool),
        free_slot_status => FreeSlotStatus(Option<FreeSlotStatus>),
        rx_offset => RxOffset(i64),
        receive_level_db => ReceiveLevelDb(Option<i32>),
        level_mark => LevelMark(Option<LevelMark>),
        receive_ready => ReceiveReady(bool),
        tx_offset => TxOffset(f64),
        tune_on => TuneOn(bool),
        tune_remaining_seconds => TuneRemainingSeconds(i64),
        refusal => Refusal(Option<TransmissionRefusal>),
        transmitter_refusal => TransmitterRefusal(Option<TransmitterRefusal>),
        period_gone_pct => PeriodGonePct(i64),
        wait_reason => WaitReason(Option<WaitReason>),
        left => Left(Option<Leaving>),
        retry_pauses => RetryPauses(Vec<RetryPause>),
        leave_count => LeaveCount(Option<LeaveCount>),
        cq_pause_left => CqPauseLeft(Option<i64>),
        tx_choice => TxChoice(Option<TxChoice>),
        next_station => NextStation(Option<NextStation>),
        udp_conditions => UdpConditions(Vec<UDPTargetCondition>),
        actual_dial_frequency => ActualDialFrequency(Option<f64>),
        actual_attenuator_db => ActualAttenuatorDb(Option<i64>),
        attenuator_refusal => AttenuatorRefusal(Option<AttenuatorRefusal>),
        actual_preamp => ActualPreamp(Option<i64>),
        value_not_set_back => ValueNotSetBack(bool),
        band_refusal => BandRefusal(Option<BandRefusal>),
        band_offers => BandOffers(Vec<BandOffer>),
        radio_abilities => RadioAbilities(Vec<RadioAbility>),
        audio_condition => AudioCondition(AudioCondition),
    }
}

flows! {
    /// An item a port of a part of a StationUI takes from its owner that answers no act. The
    /// ShackUI takes none.
    StationItem,
    /// The names of StationItem.
    StationItemName {
        decoded_message => DecodedMessage(Box<DecodedMessage>),
        ranked_message => RankedMessage(Box<RankedMessage>),
        ranked_list => RankedList(Box<RankedList>),
        sent_message => SentMessage(Message),
        qso_kept => QsoKept(QSOKept),
        qso_in_log_already => QsoInLogAlready(QSOInLogAlready),
        spectrum_row => SpectrumRow(SpectrumRow),
        detailed_spectrum_row => DetailedSpectrumRow(Box<DetailedSpectrumRow>),
    }
    to_open_pages {
        rx_frequency_emptied => RxFrequencyEmptied(RxFrequencyEmptied),
    }
}

flows! {
    /// An item with which an owner answers an act, of either UI.
    AnswerItem,
    /// The names of AnswerItem.
    AnswerItemName {
        settings_taken => SettingsTaken(SettingsTaken),
        settings_refused => SettingsRefused(SettingsRefused),
        settings_failed => SettingsFailed(SettingsFailed),
        cabrillo_file => CabrilloFile(CabrilloFile),
        cabrillo_refused => CabrilloRefused(CabrilloRefused),
        adif_file => AdifFile(ADIFFile),
        import_result => ImportResult(ImportResult),
        import_refused => ImportRefused(ImportRefused),
        ranking_refused => RankingRefused(RankingRefused),
        no_free_slot => NoFreeSlot(NoFreeSlot),
        start_refused => StartRefused(StartRefused),
        operating_mode_refused => OperatingModeRefused(OperatingModeRefused),
        strategy_selection_refused => StrategySelectionRefused(StrategySelectionRefused),
        log_again_answer => LogAgainAnswer(LogAgainAnswer),
    }
}

impl ShackActName {
    /// The limit of the act's body; for log_import that of the body of each part.
    pub const fn body_limit(self) -> BodyLimit {
        match self {
            Self::ReplaceContestFile => BodyLimit::Upload,
            Self::LogImport
            | Self::ListAudioEndpoints
            | Self::CreateSettings
            | Self::SaveShack
            | Self::CreateEntry
            | Self::UpdateEntry
            | Self::DeleteEntry
            | Self::ResetFrequencies
            | Self::UseShippedContests
            | Self::UpdateMostWanted
            | Self::UpdateCountryFile => BodyLimit::Settings,
            _ => BodyLimit::Control,
        }
    }
}

impl StationActName {
    /// The limit of the act's body.
    pub const fn body_limit(self) -> BodyLimit {
        match self {
            Self::SaveShack | Self::CreateEntry | Self::DeleteEntry | Self::SelectContest => {
                BodyLimit::Settings
            }
            _ => BodyLimit::Control,
        }
    }
}
