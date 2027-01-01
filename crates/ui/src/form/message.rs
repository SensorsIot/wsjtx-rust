//! The code and the text of each refusal and each failure an owner answers with ('CL-003-12').

use std::borrow::Cow;

use crate::flows::AnswerItem;
use wsjt_rust_qso::StartRefusal;
use wsjt_rust_ranking::RankingRefusalReason;
use wsjt_rust_settings::{SettingsFailed, SettingsFailure, SettingsRefusal, WhatRuns, NOT_A_LIST};
use wsjt_rust_shacklog::ImportRefusalReason;

/// The message of a refusal or a failure; none for an item that is neither.
pub(super) fn message(item: &AnswerItem) -> Option<Cow<'static, str>> {
    if let AnswerItem::SettingsFailed(failed) = item {
        if let Some(status) = download_status(failed) {
            return Some(Cow::Owned(format!(
                "The server of the download answered with status {status}, and nothing was \
                 changed. Try again later."
            )));
        }
        if failed.detail.as_deref() == Some(NOT_A_LIST) {
            return Some(Cow::Borrowed(
                "Club Log answered with something that is no Most Wanted list, and nothing was \
                 changed. Try again later.",
            ));
        }
    }
    refusal(item).map(|(_, text)| Cow::Borrowed(text))
}

/// The status a failed download has as its detail ('CL-055-06', 'CL-039-30').
fn download_status(failed: &SettingsFailed) -> Option<&str> {
    if failed.reason != SettingsFailure::DownloadFailed {
        return None;
    }
    failed.detail.as_deref()?.strip_prefix("status ")
}

/// The code and its fixed text of a refusal or a failure; none for an item that is neither.
pub(super) fn refusal(item: &AnswerItem) -> Option<(&'static str, &'static str)> {
    Some(match item {
        AnswerItem::SettingsTaken(_)
        | AnswerItem::CabrilloFile(_)
        | AnswerItem::AdifFile(_)
        | AnswerItem::ImportResult(_)
        | AnswerItem::LogAgainAnswer(_) => return None,
        AnswerItem::SettingsRefused(refused) => settings_refused(refused.reason, refused.what_runs),
        AnswerItem::SettingsFailed(failed) => settings_failed(failed.reason),
        AnswerItem::CabrilloRefused(_) => (
            "cabrilloRefused",
            "This contest was never selected, so it has no Cabrillo file. Choose a contest you \
             have worked.",
        ),
        AnswerItem::ImportRefused(refused) => import_refused(&refused.reason),
        AnswerItem::RankingRefused(refused) => ranking_refused(refused.refusal_reason),
        AnswerItem::NoFreeSlot(_) => (
            "noFreeSlot",
            "No free slot to move to: Tx stays. Press Free again later or set Tx by hand.",
        ),
        AnswerItem::StartRefused(refused) => start_refused(refused.reason),
        AnswerItem::OperatingModeRefused(refused) => (
            "operatingModeRefused",
            match refused.what_runs {
                WhatRuns::Auto => "Auto is on. Switch Auto off to change the mode.",
                WhatRuns::Qso => "A QSO is active. Halt it or wait for its end to change the mode.",
                WhatRuns::Transmission => {
                    "The station transmits. Wait for the end of the transmission to change the mode."
                }
                WhatRuns::Tune => "Tune is on. Switch Tune off to change the mode.",
                WhatRuns::Selection => "Something in use keeps the mode as it is.",
            },
        ),
        AnswerItem::StrategySelectionRefused(refused) => (
            "strategySelectionRefused",
            match refused.what_runs {
                WhatRuns::Auto => "Auto is on. Switch Auto off to change this.",
                WhatRuns::Qso => "A QSO is active. Halt it or wait for its end to change this.",
                WhatRuns::Transmission => {
                    "The station transmits. Wait for the end of the transmission to change this."
                }
                WhatRuns::Tune => "Tune is on. Switch Tune off to change this.",
                WhatRuns::Selection => "It is in use. Select another first.",
            },
        ),
    })
}

fn settings_refused(
    reason: SettingsRefusal,
    what_runs: Option<WhatRuns>,
) -> (&'static str, &'static str) {
    match reason {
        SettingsRefusal::InvalidSettings => (
            "invalidSettings",
            "This value is not allowed here. Correct it and try again.",
        ),
        SettingsRefusal::RevisionConflict => (
            "revisionConflict",
            "The settings were changed elsewhere meanwhile. Check the values shown and try again.",
        ),
        SettingsRefusal::EntryExists => (
            "entryExists",
            "There is already an entry of this name. Choose another.",
        ),
        SettingsRefusal::EntryUnknown => (
            "entryUnknown",
            "This entry is no longer there. Choose one of the list.",
        ),
        SettingsRefusal::CollectionFull => {
            ("collectionFull", "The list is full. Delete an entry first.")
        }
        SettingsRefusal::ContestInForce => (
            "contestInForce",
            "A contest is selected. End the contest before you replace the contest file.",
        ),
        SettingsRefusal::InUse => (
            "inUse",
            match what_runs {
                Some(WhatRuns::Auto) => "Auto is on at a station. Switch Auto off and try again.",
                Some(WhatRuns::Qso) => {
                    "A QSO is active at a station. Halt it or wait for its end and try again."
                }
                Some(WhatRuns::Transmission) => {
                    "A station transmits. Wait for the end of the transmission and try again."
                }
                Some(WhatRuns::Tune) => "Tune is on at a station. Switch Tune off and try again.",
                Some(WhatRuns::Selection) => {
                    "A station has this operating strategy selected. Select another there first."
                }
                None => "Something that uses this value runs. Wait for its end and try again.",
            },
        ),
    }
}

fn settings_failed(reason: SettingsFailure) -> (&'static str, &'static str) {
    match reason {
        SettingsFailure::StorageUnavailable => (
            "storageUnavailable",
            "The change could not be saved and nothing was changed. Check the settings directory \
             and its disk.",
        ),
        SettingsFailure::DownloadFailed => (
            "downloadFailed",
            "The download failed and nothing was changed. Check the internet connection and try \
             again.",
        ),
        SettingsFailure::InvalidCountryFile => (
            "invalidCountryFile",
            "The file that came is no country file, and the one in use stays. Try again later.",
        ),
        SettingsFailure::SettingsNotCreated => (
            "settingsNotCreated",
            "There are no settings yet, so nothing can be saved. Create new settings, or start the \
             server again if another directory is named.",
        ),
        SettingsFailure::SettingsFound => (
            "settingsFound",
            "The directory holds settings by now, so no new ones were written. Stop the server \
             and start it again to use them.",
        ),
        SettingsFailure::DirectoryNotFound => (
            "directoryNotFound",
            "The directory does not exist or cannot be read, so it was not taken. Check the path, \
             or make the directory first.",
        ),
    }
}

fn import_refused(reason: &ImportRefusalReason) -> (&'static str, &'static str) {
    match reason {
        ImportRefusalReason::ShackClosing => (
            "shackClosing",
            "The server is stopping. Import the file after its next start.",
        ),
        ImportRefusalReason::NotADIF => (
            "notADIF",
            "The file is no ADIF file. Nothing was imported; export the log as ADIF and import \
             that file.",
        ),
        ImportRefusalReason::CutOff => (
            "cutOff",
            "The file ends in the middle of a QSO, or a QSO lacks its end. Nothing was imported; \
             export the log again.",
        ),
        ImportRefusalReason::QsoUnreadable(_) => (
            "qsoUnreadable",
            "The callsign, date, time or mode of a QSO cannot be read. Nothing was imported; \
             correct the file and import it again.",
        ),
        ImportRefusalReason::NoCallsign => (
            "noCallsign",
            "The server started without a callsign, and a QSO of the file names none. Nothing was \
             imported; enter the callsign at Shack, wait for the restart and import the file \
             again.",
        ),
        ImportRefusalReason::WriteError => (
            "writeError",
            "A log file could not be read or written, so the import is not complete. Check its \
             disk and import the file again; no QSO is added twice.",
        ),
    }
}

fn start_refused(reason: StartRefusal) -> (&'static str, &'static str) {
    match reason {
        StartRefusal::SliceNotLive => (
            "sliceNotLive",
            "Nothing was started: the receiver is not ready. Start again once it is.",
        ),
        StartRefusal::CallsignOrGridUnusable => (
            "callsignOrGridUnusable",
            "Nothing was started: the callsign or the grid locator is missing or does not fit the \
             activity. Check both in the shack's Settings; EU VHF needs a grid locator of 6 \
             characters and a callsign of at most 11.",
        ),
        StartRefusal::HoundCallsNoCq => (
            "houndCallsNoCQ",
            "Nothing was started: a Hound calls no CQ. Double-click the Fox to call it, or choose \
             another activity.",
        ),
        StartRefusal::StationNotCallable => (
            "stationNotCallable",
            "Nothing was started: this message names no station that can be called. Choose another.",
        ),
        StartRefusal::NoQsoExchange => (
            "noQSOExchange",
            "Nothing was started: the QSO exchange is missing or not one of the activity. Enter it \
             beside the activity.",
        ),
        StartRefusal::ContestSerialTooHigh => (
            "contestSerialTooHigh",
            "Nothing was started: the contest serial is higher than the messages of this activity \
             can carry. Choose another activity.",
        ),
        StartRefusal::CallsignsNotSendable => (
            "callsignsNotSendable",
            "Nothing was started: the messages of this activity cannot carry these callsigns. \
             Choose another station or another activity.",
        ),
        StartRefusal::ReceiveNotReady => (
            "receiveNotReady",
            "Nothing was started: the station does not receive. Start again once it does.",
        ),
        StartRefusal::NothingToAnswer => (
            "nothingToAnswer",
            "Nothing was started: this station has said 73 to you, which needs no answer. Choose \
             another, or wait until it calls again.",
        ),
    }
}

fn ranking_refused(reason: RankingRefusalReason) -> (&'static str, &'static str) {
    match reason {
        RankingRefusalReason::AutoIsOn => (
            "autoIsOn",
            "Auto is on. Switch Auto off to change the ignore list or the alerts.",
        ),
        RankingRefusalReason::InvalidEntry => (
            "invalidEntry",
            "An entry is a country by its name in Band Activity, such as Italy, or 1 to 13 of A to Z, \
             0 to 9, /, * and ?, with a letter. Correct it.",
        ),
        RankingRefusalReason::IgnoreListFull => (
            "ignoreListFull",
            "The ignore list is full. Remove an entry first.",
        ),
    }
}
