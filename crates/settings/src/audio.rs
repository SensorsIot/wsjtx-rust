//! WsjtRustSettings: the AudioEndpoints of the PC, the items of pcAudioPort and the list the
//! settings give.

/// The identity of one ReadAudioEndpoints, by which its AudioEndpointsReading names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadAudioEndpoints {
    /// The read's identity.
    pub read: ReadId,
}

impl ReadAudioEndpoints {
    pub const ANSWER_MAX_SECONDS: i64 = 5;
    /// The wait to the next read while the radio is there and a direction lacks its AudioEndpoint
    /// ('CL-044-25'). Windows can bring the sound of a radio some seconds after its serial port.
    pub const AGAIN_SECONDS: i64 = 2;
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioEndpointsReading {
    pub read: ReadId,
    pub endpoints: Vec<ReadAudioEndpoint>,
    pub failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadAudioEndpoint {
    pub id: String,
    pub friendly_name: String,
    pub direction: AudioDirection,
    pub container_id: Option<String>,
    pub usb_parent: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioEndpointEntry {
    pub id: String,
    pub name: Option<String>,
    pub label: String,
    pub direction: AudioDirection,
    pub present: bool,
    pub radio_model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NamedAudioEndpoint {
    pub direction: AudioDirection,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioEndpointFailure {
    AudioEndpointLimit,
    AudioUnavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RadioPlace {
    pub container: Option<String>,
    pub usb_parent: Option<String>,
    pub model: Option<String>,
}

pub mod audio_endpoint_naming {
    pub const MAX_TEXT_BYTES: usize = 256;
}

/// The name of an entry: the friendly name with each run of blanks made one, without blanks at
/// its ends, after an opening bracket or before a closing one.
pub(crate) fn entry_name(friendly_name: &str) -> String {
    let words: Vec<&str> = friendly_name.split_whitespace().collect();
    let joined = words.join(" ");
    let mut name = String::with_capacity(joined.len());
    let mut chars = joined.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ' ' && matches!(chars.peek(), Some(')' | ']' | '}')) {
            continue;
        }
        name.push(c);
        if matches!(c, '(' | '[' | '{') && chars.peek() == Some(&' ') {
            chars.next();
        }
    }
    name
}

/// The AudioEndpoints the settings name: the input's id and the output's.
pub(crate) type NamedIds<'a> = [(AudioDirection, Option<&'a str>); 2];

/// The list of a reading that did not fail, or why it fails.
pub(crate) fn list_of(endpoints: &[ReadAudioEndpoint]) -> Result<(), AudioEndpointFailure> {
    let too_long =
        |text: &str| text.is_empty() || text.len() > audio_endpoint_naming::MAX_TEXT_BYTES;
    if endpoints
        .iter()
        .any(|e| too_long(&e.id) || too_long(&entry_name(&e.friendly_name)))
    {
        Err(AudioEndpointFailure::AudioEndpointLimit)
    } else {
        Ok(())
    }
}

/// audioEndpoints of a reading, marked by `place`, with an entry for each named AudioEndpoint
/// that is not present.
pub(crate) fn entries(
    endpoints: &[ReadAudioEndpoint],
    named: &NamedIds<'_>,
    last_names: &[NamedAudioEndpoint],
    place: Option<&RadioPlace>,
) -> Vec<AudioEndpointEntry> {
    let mut list: Vec<AudioEndpointEntry> = endpoints
        .iter()
        .map(|e| {
            let name = entry_name(&e.friendly_name);
            AudioEndpointEntry {
                id: e.id.clone(),
                label: name.clone(),
                name: Some(name),
                direction: e.direction,
                present: true,
                radio_model: None,
            }
        })
        .collect();
    for direction in [AudioDirection::Input, AudioDirection::Output] {
        let mut indices: Vec<usize> = (0..list.len())
            .filter(|&i| list[i].direction == direction)
            .collect();
        indices.sort_by(|&a, &b| {
            list[a]
                .name
                .cmp(&list[b].name)
                .then(list[a].id.as_bytes().cmp(list[b].id.as_bytes()))
        });
        let mut start = 0;
        while start < indices.len() {
            let mut end = start + 1;
            while end < indices.len() && list[indices[end]].name == list[indices[start]].name {
                end += 1;
            }
            if end - start > 1 {
                for (n, &i) in indices[start..end].iter().enumerate() {
                    list[i].label = format!("{} #{}", list[i].label, n + 1);
                }
            }
            start = end;
        }
        let model = place.and_then(|p| p.model.as_deref());
        if let (Some(place), Some(model)) = (place, model) {
            let own = radios_own(endpoints, direction, place);
            let entry = own.and_then(|own| {
                list.iter_mut()
                    .find(|e| e.direction == direction && e.id == own.id)
            });
            if let Some(entry) = entry {
                entry.radio_model = Some(model.to_owned());
                entry.label = format!("{} \u{2014} {}", entry.label, model);
            }
        }
    }
    for &(direction, id) in named {
        let Some(id) = id else { continue };
        if is_present(endpoints, direction, id) {
            continue;
        }
        let name = last_names
            .iter()
            .find(|n| n.direction == direction && n.id == id)
            .map(|n| n.name.clone());
        let label = format!(
            "{} \u{b7} not present",
            name.as_deref().unwrap_or("Unknown device")
        );
        list.push(AudioEndpointEntry {
            id: id.to_owned(),
            name,
            label,
            direction,
            present: false,
            radio_model: None,
        });
    }
    list
}

/// Whether an AudioEndpoint named so is present in a reading.
pub(crate) fn is_present(
    endpoints: &[ReadAudioEndpoint],
    direction: AudioDirection,
    id: &str,
) -> bool {
    endpoints
        .iter()
        .any(|e| e.direction == direction && e.id == id)
}

/// The one AudioEndpoint of a direction at the radio's place; none where there are none or several.
pub(crate) fn radios_own<'a>(
    endpoints: &'a [ReadAudioEndpoint],
    direction: AudioDirection,
    place: &RadioPlace,
) -> Option<&'a ReadAudioEndpoint> {
    let mut at_place = endpoints
        .iter()
        .filter(|e| e.direction == direction && at_radio_place(e, place));
    at_place.next().filter(|_| at_place.next().is_none())
}

fn at_radio_place(endpoint: &ReadAudioEndpoint, place: &RadioPlace) -> bool {
    at_same_place(
        (&endpoint.container_id, &endpoint.usb_parent),
        (&place.container, &place.usb_parent),
    )
}

/// Whether two things, each given by its container and its USB parent as RadioPlace defines them,
/// are at one place ('CL-044-07'): the containers both present and equal, or the USB parents both
/// present, equal without regard to case, and naming no root hub.
pub fn at_same_place(
    (container, usb_parent): (&Option<String>, &Option<String>),
    (other_container, other_usb_parent): (&Option<String>, &Option<String>),
) -> bool {
    let same_container = matches!(
        (container, other_container),
        (Some(a), Some(b)) if a == b
    );
    let no_root_hub = |text: &str| !text.to_ascii_uppercase().contains("ROOT_HUB");
    let same_usb_parent = matches!(
        (usb_parent, other_usb_parent),
        (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) && no_root_hub(a) && no_root_hub(b)
    );
    same_container || same_usb_parent
}

/// audioLastNames renewed by a reading: the last known name of each AudioEndpoint named, of
/// no other.
pub(crate) fn renewed_names(
    endpoints: &[ReadAudioEndpoint],
    named: &NamedIds<'_>,
    last_names: &[NamedAudioEndpoint],
) -> Vec<NamedAudioEndpoint> {
    named
        .iter()
        .filter_map(|&(direction, id)| {
            let id = id?;
            let read = endpoints
                .iter()
                .find(|e| e.direction == direction && e.id == id);
            match read {
                Some(e) => Some(NamedAudioEndpoint {
                    direction,
                    id: id.to_owned(),
                    name: entry_name(&e.friendly_name),
                }),
                None => last_names
                    .iter()
                    .find(|n| n.direction == direction && n.id == id)
                    .cloned(),
            }
        })
        .collect()
}
