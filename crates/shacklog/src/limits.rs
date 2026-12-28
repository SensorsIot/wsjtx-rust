//! The limits of the shack log and the fixed values of its connection to the external logs. A value
//! that names no source is a choice; what it weighs stands with it.

pub mod log_limits {
    /// How long a read or a write waits for a file another program has locked, in time that has
    /// passed. A backup or a virus scanner holds a file briefly; a longer lock is told to the operator
    /// as a QSO not logged while he still remembers it.
    pub const FILE_WAIT_SECONDS: i64 = 5;
    /// The longest value of a field, in characters: far above any field of a QSO, and low enough
    /// that a faulty length brings no page of text into the log.
    pub const FIELD_CHARACTERS_MAX: usize = 1024;
    /// How far apart the starts of one QSO may lie in two logs. A time without seconds alone moves
    /// a start by up to 59 s, and programs take another moment of the QSO as its start; a longer
    /// time would take a real second QSO for the first and lose it.
    pub const CONSOLIDATION_SECONDS: i64 = 120;
    /// How long all runs of TQSL for one callsign log may take, in time that has passed. The
    /// operator waits for the shack's end meanwhile; what is left goes at the next end.
    pub const LOTW_UPLOAD_MAX_SECONDS: i64 = 45;
    /// Few, so that a slow PC or connection still sends some QSOs at each end of the shack.
    pub const LOTW_FIRST_PART_QSOS_MAX: usize = 100;
    /// Many, since each part costs two runs of TQSL, and not all, since each part taken is marked
    /// sent also where the time ends before the rest.
    pub const LOTW_PART_QSOS_MAX: usize = 1000;
    /// How many records TQSL could not sign are shown of one callsign log: a large log must pass
    /// the operator link's slow connection.
    pub const LOTW_NOT_SIGNED_SHOWN_MAX: usize = 100;
}

pub mod log_file {
    pub const FILE_NAME: &str = "wsjt-rust-shacklog-<callsign>.adi";
    pub const FILE_NAME_WITHOUT_CALLSIGN: &str = "wsjt-rust-shacklog.adi";
}

pub mod protocol_values {
    /// As WSJT-X, which calls schema 1 broken (Network/MessageClient.cpp).
    pub const FIRST_SCHEMA: u32 = 2;
    /// Builder::schema_number of WSJT-X (Network/NetworkMessage.hpp).
    pub const SCHEMA_MAX: u32 = 3;
    /// NetworkMessage::pulse of WSJT-X, in time that has passed.
    pub const PULSE_SECONDS: i64 = 15;
    pub const INSTANCE_NAME: &str = "wsjt-rust";
    pub const UDP_TARGETS_MAX: usize = 16;
    /// How long after a band change no decoded message is sent, as a share of a period, in time
    /// that has passed: the 600 ms for each second of the period of no_decodes_to_UDP in
    /// widgets/mainwindow.cpp of WSJT-X.
    pub const DECODE_HOLD_SHARE: f64 = 0.6;
}
