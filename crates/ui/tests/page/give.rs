//! What the owners give the UIs in the tests: the base values of the ShackUI and of a StationUI,
//! each a value its owner can give, and the items of a period, all of the real types.

use wstx_bandpicture::FeedCondition;
use wstx_radiocontroller::{AudioCondition, BandOffer, LevelMode, RadioAbility};
use wstx_ranking::band_picture::DecodedMessage as RankedDecoded;
use wstx_ranking::receive::PeriodDecoded;
use wstx_ranking::settings::Continent as RankingContinent;
use wstx_ranking::{DisplayedDXCCEntity, GridDistance, Highlight, RankedList, RankedMessage};
use wstx_settings::{
    builtin_operating_strategies, contest_table, Activity, Continent, DisplaySettings,
    OperatingMode, RadioChoice, RadioKind, RunDirectory, StationLetter, Theme, WaterfallRows,
};
use wstx_shacklog::LogFileRead;
use wstx_shacktime::{CurrentTimeMs, ShackTimeCondition};
use wstx_ui::{ShackValue, SourcedItem, StationItem, StationValue, TransmitCondition};

/// The start of the base period: 12:00:00 UTC, an even FT8 period.
pub const T0: i64 = 1_797_768_000_000;

/// The UTC of a moment, HH:MM:SS.
pub fn utc(ms: i64) -> String {
    let seconds = ms.div_euclid(1000).rem_euclid(86_400);
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// The display settings of the first start.
pub fn display() -> DisplaySettings {
    DisplaySettings {
        theme: DisplaySettings::THEME,
        waterfall_rows: DisplaySettings::WATERFALL_ROWS,
        zero_db: DisplaySettings::ZERO_DB,
        gain_db: DisplaySettings::GAIN_DB,
        speed: DisplaySettings::SPEED,
        flatten: DisplaySettings::FLATTEN,
        spectrum_line: DisplaySettings::SPECTRUM_LINE,
        signal_height_px: None,
        distance_in_miles: DisplaySettings::DISTANCE_IN_MILES,
        alert_sound: DisplaySettings::ALERT_SOUND,
        alert_notification: DisplaySettings::ALERT_NOTIFICATION,
        tx_messages_to_rx_frequency: DisplaySettings::TX_MESSAGES_TO_RX_FREQUENCY,
        show_fox_codes: DisplaySettings::SHOW_FOX_CODES,
    }
}

/// The display settings with a change.
pub fn display_with(change: impl FnOnce(&mut DisplaySettings)) -> ShackValue {
    let mut settings = display();
    change(&mut settings);
    ShackValue::DisplaySettings(settings)
}

/// The IC-7300, as the settings and the radio controller name it.
pub fn ic7300() -> RadioChoice {
    RadioChoice {
        model: "IC-7300".into(),
        kind: RadioKind::Cat,
        slices_offered: 1,
    }
}

/// The ShackUI's values of a shack with station A active and nothing wrong.
pub fn shack_base() -> Vec<ShackValue> {
    vec![
        ShackValue::ShackClosing(false),
        ShackValue::LevelMode(LevelMode::Automatic),
        ShackValue::Warnings(Vec::new()),
        ShackValue::RadioNotReady(Vec::new()),
        ShackValue::RetryAfterMs(None),
        ShackValue::Meters(None),
        ShackValue::RadioFound(Some(ic7300())),
        ShackValue::RadioDiffers(false),
        ShackValue::NoRadio(false),
        ShackValue::SlicesOffered(1),
        ShackValue::AttachedLetters(vec!["A".into()]),
        ShackValue::SlicesLost(Vec::new()),
        ShackValue::CurrentTimeMs(CurrentTimeMs(T0 + 3_000)),
        ShackValue::TimeCondition(ShackTimeCondition::Synchronized),
        ShackValue::LotwUploadFailure(None),
        ShackValue::LogFileRead(Some(LogFileRead::RecordsRead)),
        ShackValue::NotLoggedQsos(Vec::new()),
        ShackValue::Callsign("HB9BLA".into()),
        ShackValue::GridLocator("JN47".into()),
        ShackValue::OperatingStrategies(builtin_operating_strategies()),
        ShackValue::Contests(contest_table()),
        ShackValue::SelectedContest(Box::new(None)),
        ShackValue::ContestSelectedAt(None),
        ShackValue::SelectionEnd(None),
        ShackValue::Radio(Some(ic7300())),
        ShackValue::SliceCount(1),
        ShackValue::StationUIPlaces(Vec::new()),
        ShackValue::StationUIShown(None),
        ShackValue::RunDirectory(RunDirectory {
            path: None,
            missing: false,
        }),
        ShackValue::DisplaySettings(display()),
        ShackValue::UnusableSaved(Vec::new()),
        ShackValue::RenamedStrategies(Vec::new()),
        ShackValue::ShackContinent(Some(Continent::Eu)),
    ]
}

/// The StationUI's values of a station on 20 m FT8, receiving, Auto off, nothing wrong.
pub fn station_base(station: StationLetter) -> Vec<StationValue> {
    let abilities = vec![
        RadioAbility::KeyOverLink,
        RadioAbility::SetPower,
        RadioAbility::Split,
        RadioAbility::DataRadioMode,
        RadioAbility::ReadAlc,
        RadioAbility::ReadPower,
        RadioAbility::ReadSwr,
    ];
    let offers = ["40m", "20m", "15m"]
        .iter()
        .map(|band| BandOffer {
            band: (*band).into(),
            outside_radio: false,
        })
        .collect();
    vec![
        StationValue::StationLetter(station),
        StationValue::OperatingMode(OperatingMode::Ft8),
        StationValue::Band(Some("20m".into())),
        StationValue::ActivityInForce(Activity::None),
        StationValue::AutoOn(false),
        StationValue::OffReason(None),
        StationValue::EmergencyHaltCause(None),
        StationValue::TransmitCondition(TransmitCondition::On),
        StationValue::SliceLive(true),
        StationValue::OnAir(false),
        StationValue::HoundVerified(false),
        StationValue::FoxVerificationResult(Vec::new()),
        StationValue::MessageToSend(None),
        StationValue::WaitingStart(None),
        StationValue::SelectedStrategy(Box::new(builtin_operating_strategies().remove(0))),
        StationValue::SpecialActivity(Activity::None),
        StationValue::QsoExchange(None),
        StationValue::TxPower(None),
        StationValue::PropagationMode(None),
        StationValue::IgnoreList(Vec::new()),
        StationValue::OwnContinent(Some(Continent::Eu)),
        StationValue::OperatorAlertHistory(Vec::new()),
        StationValue::HeardBy(Vec::new()),
        StationValue::HeardByCount(0),
        StationValue::OtherStationHearing(None),
        StationValue::FeedCondition(FeedCondition::Connected),
        StationValue::ReceptionReportLost(false),
        StationValue::FreeSlotStatus(None),
        StationValue::RxOffset(1500),
        StationValue::ReceiveLevelDb(Some(30)),
        StationValue::LevelMark(None),
        StationValue::ReceiveReady(true),
        StationValue::NotReadyReason(None),
        StationValue::TxOffset(1500.0),
        StationValue::TuneOn(false),
        StationValue::TuneRemainingSeconds(0),
        StationValue::Refusal(None),
        StationValue::TransmitterRefusal(None),
        StationValue::PeriodGonePct(0),
        StationValue::WaitReason(None),
        StationValue::Left(None),
        StationValue::RetryPauses(Vec::new()),
        StationValue::LeaveCount(None),
        StationValue::CqPauseLeft(None),
        StationValue::TxChoice(None),
        StationValue::UdpConditions(Vec::new()),
        StationValue::ActualDialFrequency(Some(14_074_000.0)),
        StationValue::BandRefusal(None),
        StationValue::BandOffers(offers),
        StationValue::RadioAbilities(abilities),
        StationValue::AudioCondition(AudioCondition::AudioRunning),
    ]
}

/// The values with one of them given anew.
pub fn with_station(mut values: Vec<StationValue>, changed: StationValue) -> Vec<StationValue> {
    let name = changed.name();
    values.retain(|v| v.name() != name);
    values.push(changed);
    values
}

/// The values with one of them given anew.
pub fn with_shack(mut values: Vec<ShackValue>, changed: ShackValue) -> Vec<ShackValue> {
    let name = changed.name();
    values.retain(|v| v.name() != name);
    values.push(changed);
    values
}

/// The values with one of them not given.
pub fn without_station(
    mut values: Vec<StationValue>,
    name: wstx_ui::StationValueName,
) -> Vec<StationValue> {
    values.retain(|v| v.name() != name);
    values
}

/// The theme of the display settings.
pub fn theme(theme: Theme) -> ShackValue {
    display_with(|d| d.theme = theme)
}

/// The rows of the waterfall.
pub fn rows(rows: WaterfallRows) -> ShackValue {
    display_with(|d| d.waterfall_rows = rows)
}

/// A decoded message as ranking carries it: 1200 Hz, -7 dB, DT +0.2.
pub fn decoded(number: u32, content: &str, period_start_ms: i64) -> RankedDecoded {
    RankedDecoded {
        content: content.into(),
        frequency_hz: 1200.0,
        period_start_ms,
        snr_db: -7,
        dt_s: 0.2,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: None,
        message_number: number,
        for_rx_frequency: false,
    }
}

/// The RankedMessage of a decoded message, ranked first, a candidate of the United States 4523
/// km away at 285°.
pub fn ranked(number: u32, content: &str, period_start_ms: i64) -> RankedMessage {
    RankedMessage {
        decoded_message: decoded(number, content, period_start_ms),
        dxpedition_addressee: None,
        rank: Some(1),
        result_kind: Some(wstx_ranking::RankingResultKind::Candidate),
        grey: false,
        why: Some("new DXCC".into()),
        contest_result: None,
        dxcc_entity: Some(DisplayedDXCCEntity {
            shown_name: "United States".into(),
            continent: RankingContinent::Na,
            cq_zone: 5,
            itu_zone: 8,
            km: Some(6300),
            miles: None,
        }),
        grid_distance: Some(GridDistance {
            km: 4523,
            azimuth_deg: 285,
            miles: None,
        }),
        flags: Vec::new(),
        callsign_standing: None,
        highlight: Some(Highlight::Cq),
    }
}

/// The RankedList of a period with these RankedMessages, in their order, complete.
pub fn ranked_list(period_start_ms: i64, ranked_messages: Vec<RankedMessage>) -> RankedList {
    let first = ranked_messages
        .iter()
        .map(|m| m.decoded_message.message_number)
        .min()
        .unwrap_or(1);
    let next = ranked_messages
        .iter()
        .map(|m| m.decoded_message.message_number + 1)
        .max()
        .unwrap_or(first);
    RankedList {
        period_decoded: PeriodDecoded {
            period_start_ms,
            first_number: first,
            next_number: next,
            complete: true,
            transmit_period: false,
            decoded_late: false,
        },
        ranked_messages,
        off_band: false,
        tally: None,
    }
}

/// An item of the first source.
pub fn sourced(item: StationItem) -> SourcedItem {
    let source = match &item {
        StationItem::DecodedMessage(_)
        | StationItem::RankedMessage(_)
        | StationItem::RankedList(_) => Some(1),
        _ => None,
    };
    SourcedItem { source, item }
}

/// The items of one period: its RankedMessages and then its RankedList.
pub fn period(period_start_ms: i64, ranked_messages: Vec<RankedMessage>) -> Vec<SourcedItem> {
    let mut items: Vec<SourcedItem> = ranked_messages
        .iter()
        .map(|m| sourced(StationItem::RankedMessage(Box::new(m.clone()))))
        .collect();
    items.push(sourced(StationItem::RankedList(Box::new(ranked_list(
        period_start_ms,
        ranked_messages,
    )))));
    items
}

/// Three CQs of one period, ranked in this order.
pub fn three_cqs(period_start_ms: i64, first_number: u32) -> Vec<RankedMessage> {
    ["CQ K1ABC FN42", "CQ DL1XYZ JO62", "CQ JA1AAA PM95"]
        .iter()
        .enumerate()
        .map(|(at, content)| {
            let mut m = ranked(first_number + at as u32, content, period_start_ms);
            m.rank = Some(at as u32 + 1);
            m.decoded_message.frequency_hz = 600.0 + 400.0 * at as f64;
            m
        })
        .collect()
}
