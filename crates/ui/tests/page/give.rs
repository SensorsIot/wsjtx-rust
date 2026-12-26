//! What the owners give the UIs in the tests: the base values of the ShackUI and of a StationUI,
//! each a value its owner can give, and the items of a period, all of the real types.

use wsjt_rust_bandpicture::FeedCondition;
use wsjt_rust_radiocontroller::{AudioCondition, BandOffer, LevelMode, RadioAbility};
use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DecodedMessage as RankedDecoded, MessageFamily,
    PayloadFields, StandardFields,
};
use wsjt_rust_ranking::qso::{QSOExchange, QSOExchangeKind};
use wsjt_rust_ranking::receive::PeriodDecoded;
use wsjt_rust_ranking::settings::Continent as RankingContinent;
use wsjt_rust_ranking::{DisplayedDXCCEntity, GridDistance, RankedList, RankedMessage, WhyText};
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, Activity, Continent, DisplaySettings,
    OperatingMode, RadioChoice, RadioKind, RunDirectory, SettingsQuestion, StationLetter, Theme,
    WaterfallRows,
};
use wsjt_rust_shacklog::LogFileRead;
use wsjt_rust_shacktime::{CurrentTimeMs, ShackTimeCondition};
use wsjt_rust_ui::{
    ActAnswer, ActId, LinksSeam, ShackValue, SourcedItem, StationAct, StationItem,
    StationLinksSeam, StationOwnersSeam, StationUI, StationUISeams, StationValue,
    TransmitCondition,
};

/// The start of the base period: 12:00:00 UTC, an even FT8 period.
pub const T0: i64 = 1_797_768_000_000;

/// The two highlights of TC-007-006's rowGround: one with black text, which the fixtures give, and
/// one with white text.
pub const BLACK_ON: &str = "#ff6666";
pub const WHITE_ON: &str = "#0000ff";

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
        ShackValue::LotwUploadFailures(Vec::new()),
        ShackValue::LogsWithoutStationLocation(Vec::new()),
        ShackValue::LotwNotSigned(Vec::new()),
        ShackValue::LotwNotSignedQsos(Vec::new()),
        ShackValue::LotwStationLocations(Vec::new()),
        ShackValue::LogFileRead(Some(LogFileRead::RecordsRead)),
        ShackValue::UnreadableCallsignLogs(Vec::new()),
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
        ShackValue::SettingsQuestion(SettingsQuestion::None),
        ShackValue::QuestionDirectory(None),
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

/// A working frequency offered for the station, inside the radio and not the desired one.
pub fn offer(band: &str, dial_frequency_hz: i64) -> BandOffer {
    BandOffer {
        band: band.into(),
        dial_frequency_hz,
        outside_radio: false,
        desired: false,
    }
}

/// The offer, which the slice twin keeps its slice at.
pub fn desired(offer: BandOffer) -> BandOffer {
    BandOffer {
        desired: true,
        ..offer
    }
}

/// The offer, outside what the radio can be set to or transmit on.
pub fn outside(offer: BandOffer) -> BandOffer {
    BandOffer {
        outside_radio: true,
        ..offer
    }
}

/// What the slice twin gives when the station on 20 m goes from 14.074 to 14.090 MHz: the dial and
/// the desired offer change, the band stays.
pub fn dial_on_the_same_band() -> Vec<StationValue> {
    vec![
        StationValue::ActualDialFrequency(Some(14_090_000.0)),
        StationValue::BandOffers(vec![
            offer("20m", 14_074_000),
            desired(offer("20m", 14_090_000)),
        ]),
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
    let offers = vec![
        offer("40m", 7_074_000),
        desired(offer("20m", 14_074_000)),
        offer("15m", 21_074_000),
    ];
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
        StationValue::OtherCallsign(None),
        StationValue::BusyWith(None),
        StationValue::RepetitionCount(None),
        StationValue::RepetitionLimitReached(false),
        StationValue::HoundLimitReached(false),
        StationValue::WaitingStart(None),
        StationValue::HeldStartRefused(None),
        StationValue::SelectedStrategy(Box::new(builtin_operating_strategies().remove(0))),
        StationValue::SpecialActivity(Activity::None),
        StationValue::QsoExchange(None),
        StationValue::TxPower(None),
        StationValue::PropagationMode(None),
        StationValue::IgnoreList(Vec::new()),
        StationValue::OwnContinent(Some(Continent::Eu)),
        StationValue::OperatorAlertHistory(Vec::new()),
        StationValue::HeardBy(Vec::new()),
        StationValue::HeardByCount(Some(0)),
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
    name: wsjt_rust_ui::StationValueName,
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

/// The text of a hashed callsign that is not filled in.
const NOT_FILLED_IN: &str = "<...>";

/// One callsign field as the decoder gives it: `<CALLSIGN>` a hashed callsign, `<...>` one not filled
/// in, which has no text, else a callsign.
fn callsign_field(word: &str) -> CallsignField {
    match word.strip_prefix('<').and_then(|w| w.strip_suffix('>')) {
        Some(inner) => CallsignField {
            callsign_kind: CallsignFieldKind::IsHash,
            text: (word != NOT_FILLED_IN).then(|| inner.into()),
            hash_bits: Some(22),
            hash_value: Some(1),
        },
        None => CallsignField {
            callsign_kind: CallsignFieldKind::IsCallsign,
            text: Some(word.into()),
            hash_bits: None,
            hash_value: None,
        },
    }
}

/// The word looks like a callsign: letters and digits with at least one of each, or hashed.
fn is_callsign(word: &str) -> bool {
    let plain = word.trim_start_matches('<').trim_end_matches('>');
    plain.len() >= 3
        && plain.chars().any(|c| c.is_ascii_digit())
        && plain.chars().any(|c| c.is_ascii_alphabetic())
        && plain.chars().all(|c| c.is_ascii_alphanumeric() || c == '/')
}

/// The QSO exchange of the last word of a standard message, and whether it carries R.
fn exchange_of(word: Option<&str>) -> Option<(QSOExchange, bool)> {
    let exchange = |kind, text: Option<&str>, number| QSOExchange {
        exchange_kind: kind,
        text_value: text.map(Into::into),
        numeric_value: number,
    };
    let Some(word) = word else {
        return Some((exchange(QSOExchangeKind::Blank, None, None), false));
    };
    if matches!(word, "RRR" | "RR73" | "73") {
        return Some((
            exchange(QSOExchangeKind::RogerOr73, Some(word), None),
            false,
        ));
    }
    let (ack, report) = match word.strip_prefix('R') {
        Some(rest) if rest.starts_with(['-', '+']) => (true, rest),
        _ => (false, word),
    };
    if report.starts_with(['-', '+']) {
        let number = report.parse::<i32>().ok()?;
        return Some((exchange(QSOExchangeKind::Report, None, Some(number)), ack));
    }
    let b = word.as_bytes();
    let grid = b.len() == 4
        && (b'A'..=b'R').contains(&b[0])
        && (b'A'..=b'R').contains(&b[1])
        && b[2].is_ascii_digit()
        && b[3].is_ascii_digit();
    grid.then(|| (exchange(QSOExchangeKind::Grid, Some(word), None), false))
}

/// The family and fields the decoder gives a standard message: `CQ [NA] FROM [GRID]` or
/// `TO FROM [EXCHANGE]`; any other content gets neither.
fn fields_of(content: &str) -> (Option<MessageFamily>, Option<PayloadFields>) {
    let words: Vec<&str> = content.split_whitespace().collect();
    let (to, rest) = match words.as_slice() {
        ["CQ", directed, rest @ ..]
            if rest.len() == 2 && directed.chars().all(|c| c.is_ascii_uppercase()) =>
        {
            (format!("CQ {directed}"), rest)
        }
        ["CQ", rest @ ..] => ("CQ".to_string(), rest),
        [to, rest @ ..] if is_callsign(to) => (to.to_string(), rest),
        _ => return (None, None),
    };
    let (from, last) = match rest {
        [from] => (*from, None),
        [from, last] => (*from, Some(*last)),
        _ => return (None, None),
    };
    if from != NOT_FILLED_IN && !is_callsign(from) {
        return (None, None);
    }
    let Some((exchange, ack)) = exchange_of(last) else {
        return (None, None);
    };
    let to_callsign = if to.starts_with("CQ") {
        CallsignField {
            callsign_kind: CallsignFieldKind::IsToken,
            text: Some(to),
            hash_bits: None,
            hash_value: None,
        }
    } else {
        callsign_field(&to)
    };
    (
        Some(MessageFamily::Standard),
        Some(PayloadFields::Standard(StandardFields {
            to_callsign,
            from_callsign: callsign_field(from),
            ack,
            exchange,
        })),
    )
}

/// A decoded message as ranking carries it: 1200 Hz, -7 dB, DT +0.2, with the family and the
/// fields the decoder gives its content.
pub fn decoded(number: u32, content: &str, period_start_ms: i64) -> RankedDecoded {
    let (family, fields) = fields_of(content);
    RankedDecoded {
        content: content.into(),
        frequency_hz: 1200.0,
        period_start_ms,
        snr_db: -7,
        dt_s: 0.2,
        a_priori: None,
        low_confidence: false,
        family,
        fields,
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
        result_kind: Some(wsjt_rust_ranking::RankingResultKind::Candidate),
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
        highlight: Some(BLACK_ON.into()),
    }
}

/// The RankedMessage of a message to the shack's callsign from a hashed callsign not filled in, with
/// this report: it names no other station, so it has no rank and no facts of one.
pub fn from_unresolved_hash(number: u32, report: &str, period_start_ms: i64) -> RankedMessage {
    let content = format!("HB9BLA {NOT_FILLED_IN} {report}");
    let decoded_message = decoded(number, &content, period_start_ms);
    let Some(PayloadFields::Standard(fields)) = &decoded_message.fields else {
        panic!("a standard message: {decoded_message:?}");
    };
    let sender = &fields.from_callsign;
    assert_eq!(sender.callsign_kind, CallsignFieldKind::IsHash);
    assert_eq!(sender.text, None, "not filled in");
    RankedMessage {
        decoded_message,
        rank: None,
        result_kind: None,
        why: Some(WhyText::NO_OTHER_STATION.into()),
        dxcc_entity: None,
        grid_distance: None,
        ..ranked(number, &content, period_start_ms)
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
    SourcedItem {
        source,
        hidden: false,
        item,
    }
}

/// This RankedList as the StationUI gives it for a period that a change of the band or OperatingMode
/// has hidden: with the mark hidden ('CL-003-08').
pub fn of_hidden_period(list: RankedList) -> SourcedItem {
    SourcedItem {
        hidden: true,
        ..sourced(StationItem::RankedList(Box::new(list)))
    }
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

/// The owners and the links of a StationUI that is given no act: they take nothing.
struct Quiet;

impl StationOwnersSeam for Quiet {
    fn request(&mut self, _id: ActId, act: StationAct) {
        panic!("no act is given in this run: {act:?}");
    }
}

impl LinksSeam<StationValue> for Quiet {
    fn shown_value(&mut self, _value: &StationValue) {}
    fn act_answer(&mut self, _id: ActId, _answer: ActAnswer) {}
}

impl StationLinksSeam for Quiet {
    fn shown_item(&mut self, _item: &SourcedItem) {}
}

/// The real StationUI with these values, for what it gives a BrowserPage at its opening
/// (StationUI::shown).
pub fn quiet_station_ui(values: Vec<StationValue>) -> StationUI {
    let mut ui = StationUI::new(StationUISeams {
        owners: Box::new(Quiet),
        links: Box::new(Quiet),
    });
    for value in values {
        ui.value(value);
    }
    ui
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
