//! DetailTests of what the shack's thread takes first and tells the radio controller.

use wsjt_rust_radiocontroller::{HaltCause, NamedAudioEndpoints};
use wsjt_rust_settings::{
    SaveShack, SettingChange, SettingsAnswer, SettingsConnection, SettingsRefusal, SettingsRefused,
    SettingsRequest, SettingsTaken,
};
use wsjt_rust_ui::{EmergencyHaltRequest, ShackAct};

use super::{halts_first, named_audio_endpoints};
use crate::threads::ShackEvent;

fn save(changes: Vec<SettingChange>) -> SettingsRequest {
    SettingsRequest::SaveShack(SaveShack {
        expected_revision: None,
        changes,
    })
}

#[test]
fn every_way_to_an_emergency_halt_overtakes_what_waits() {
    let halt = ShackAct::EmergencyHaltRequest(EmergencyHaltRequest);
    let events = halts_first(vec![
        ShackEvent::RadioChanged,
        ShackEvent::HaltCauseSeen(HaltCause::OperatorAsked),
        ShackEvent::PcSessionEnds,
        ShackEvent::Act(halt, Box::new(|_| {})),
        ShackEvent::EmergencyHaltRequest,
    ]);
    assert!(matches!(
        events[..],
        [
            ShackEvent::HaltCauseSeen(_),
            ShackEvent::Act(..),
            ShackEvent::EmergencyHaltRequest,
            ShackEvent::RadioChanged,
            ShackEvent::PcSessionEnds,
        ]
    ));
}

#[test]
fn an_audio_endpoint_is_named_by_a_save_shack_that_was_taken() {
    let input = save(vec![
        SettingChange::CallFirst(true),
        SettingChange::InputAudioEndpoint(Some("the same id".to_owned())),
    ]);
    let output = save(vec![SettingChange::OutputAudioEndpoint(None)]);
    let answers = [
        (
            SettingsConnection::ShackSettingsUI,
            SettingsAnswer::Taken(SettingsTaken { request: input }),
        ),
        (
            SettingsConnection::ShackSettingsUI,
            SettingsAnswer::Refused(SettingsRefused {
                request: output,
                reason: SettingsRefusal::InUse,
                field: None,
                what_runs: None,
            }),
        ),
    ];
    assert_eq!(
        named_audio_endpoints(&answers),
        NamedAudioEndpoints {
            input: true,
            output: false,
        }
    );
    assert_eq!(
        named_audio_endpoints(&answers[1..]),
        NamedAudioEndpoints::default()
    );
}
