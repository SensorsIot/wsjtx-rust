//! WstxSettings: the AudioEndpoints of the PC, the items of pcAudioPort and the list the
//! settings give.

/// The identity of one ReadAudioEndpoints, by which its AudioEndpointsReading names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadId(pub u64);

/// WstxSettings::ReadAudioEndpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadAudioEndpoints {
    /// The read's identity.
    pub read: ReadId,
}

impl ReadAudioEndpoints {
    /// answerMaxSeconds.
    pub const ANSWER_MAX_SECONDS: i64 = 5;
}

/// WstxSettings::AudioEndpointsReading.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioEndpointsReading {
    /// read.
    pub read: ReadId,
    /// endpoints.
    pub endpoints: Vec<ReadAudioEndpoint>,
    /// failed.
    pub failed: bool,
}

/// WstxSettings::ReadAudioEndpoint.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadAudioEndpoint {
    /// id.
    pub id: String,
    /// friendlyName.
    pub friendly_name: String,
    /// direction.
    pub direction: AudioDirection,
    /// containerId.
    pub container_id: Option<String>,
    /// usbParent.
    pub usb_parent: Option<String>,
}

/// WstxSettings::AudioDirection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioDirection {
    /// input.
    Input,
    /// output.
    Output,
}

/// WstxSettings::AudioEndpointEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioEndpointEntry {
    /// id.
    pub id: String,
    /// name.
    pub name: Option<String>,
    /// label.
    pub label: String,
    /// direction.
    pub direction: AudioDirection,
    /// present.
    pub present: bool,
    /// radioModel.
    pub radio_model: Option<String>,
}

/// WstxSettings::NamedAudioEndpoint.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NamedAudioEndpoint {
    /// direction.
    pub direction: AudioDirection,
    /// id.
    pub id: String,
    /// name.
    pub name: String,
}

/// WstxSettings::AudioEndpointFailure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioEndpointFailure {
    /// audioEndpointLimit.
    AudioEndpointLimit,
    /// audioUnavailable.
    AudioUnavailable,
}

/// WstxSettings::RadioPlace.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RadioPlace {
    /// container.
    pub container: Option<String>,
    /// usbParent.
    pub usb_parent: Option<String>,
    /// model.
    pub model: Option<String>,
}

/// WstxSettings::AudioEndpointNaming.
pub mod audio_endpoint_naming {
    /// maxTextBytes.
    pub const MAX_TEXT_BYTES: usize = 256;
}
