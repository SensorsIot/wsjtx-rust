//! The courses of a station: whole runs of events, with the decoded messages of each period given and
//! the message to send, the RankedList and the shack log read (TC-039-062 with Auto on, TC-010-030 with
//! Auto off).

mod bench;
mod shack_log;
mod tc_010_030_manual;
mod tc_039_062_auto;

#[path = "../../../receive/tests/shack/convert.rs"]
mod convert;
#[allow(dead_code, reason = "the courses use a part of it")]
#[path = "../../../shacklog/tests/support/folder.rs"]
mod folder;
#[allow(dead_code, reason = "the courses use a part of it")]
#[path = "../../../qso/tests/common/messages.rs"]
mod messages;
#[allow(dead_code, reason = "the courses use a part of it")]
#[path = "../../../shacklog/tests/support/real.rs"]
mod real;
#[path = "../../../shacklog/tests/support/real_port.rs"]
mod real_port;

/// The shack's callsign.
const OWN: &str = "HB9BLA";
/// The first other station of a course.
const HIS: &str = "K1ABC";
