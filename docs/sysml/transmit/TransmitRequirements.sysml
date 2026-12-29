package WsjtRustTransmitRequirements {
    doc /* The rules of transmit and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-009-02'> 'The start of a transmission in its period' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST plan each transmission for the next own period of the
             OperatingMode on the shack time, inside its start window (latestStartPct) and
             while samples remain.
             A period overlapping the last one spent by a start, refusal or late approval
             is ineligible. A late start skips elapsed samples to keep the end in place.
             Once requested, the timing follows elapsed time. An approval too late for
             either bound goes back without a refusal.
             Unless a tune already occupies the station, unsynchronized shack time at
             the request or at the check before giving the waveform prevents transmission
             with shackTimeNotSynchronized. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-006-001'> 'A start planned for its period' {
        subject transmit : WsjtRustTransmit::Transmit;
        objective { verify 'CL-009-02'; }
    }

    requirement <'CL-111-01'> 'The life of transmit' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST start idle with neither refusal and carry over only the Tx
             offset from the StationRecord, in whole Hz and brought into txOffsetRange. The
             station gives permission (transmitAllowed) and reads onAir to keep that permission
             while the transmitter twin's approval holds. Receive also reads onAir.
             After a refusal the QSO's message waits for the next own period if still
             present. The controls see why a transmission or Tune was refused. */
        require 'CL-009-03' { in :>> transmit = transmit; }
        require 'CL-111-06' { in :>> transmit = transmit; }
        require 'CL-009-16' { in :>> transmit = transmit; }
        require 'CL-111-11' { in :>> transmit = transmit; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-009-03'> 'A message on the air in its period' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* With transmitAllowed and the QSO's messageToSend, transmit MUST request
             the transmitter in each eligible own period unless it refuses the transmission.
             It gives audio only with approval and returns an approval received while idle.
             Before transmit gives the waveform, it takes the latest message and cancels
             the request if the message disappears or own parity or OperatingMode changes.
             After that, these changes leave the waveform alone.
             A nonzero shift fixes the Tx offset at the request. With zero shift it
             is fixed when transmit gives the waveform. Transmit accepts changes within
             txOffsetRange from the QSO, Auto and the waterfall, except from the waterfall
             while Auto is on.
             At AudioStarted the QSO gets one TransmissionStarted and Rx Frequency gets
             the same Message with the packed text, Tx offset, period start and no SNR.
             After that start, AudioEnded releases the transmitter and gives the QSO one
             TransmissionCompleted with that Message. The radio thread delivers pending
             AudioEnded before transmit enforces the release deadline, even in a late round.
             The release deadline follows elapsed time from waveform handoff and stands
             even if AudioStarted is late or missing. At expiry transmit halts the audio
             and releases the transmitter.
             A TransmitterRefused stops message audio at once and gives notApproved if
             audio has yet to start. Neither refusal nor timeout gives a completion. */
        require 'CL-009-02' { in :>> transmit = transmit; }
        require 'CL-009-10' { in :>> transmit = transmit; }
        require 'CL-009-01' { in :>> transmit = transmit; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-16'> 'The halt of transmission' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* At each false transmitAllowed, even a repeated one, transmit MUST send
             HaltAudio and ReleaseTransmitter with atHalt true at once, even when idle.
             This cancels a pending or running transmission or Tune without a QSO completion.
             No request for the transmitter goes out while permission is absent. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-006-006'> 'A message of the QSO on the band' {
        subject transmit : WsjtRustTransmit::Transmit;
        objective { verify 'CL-009-03'; }
    }

    requirement <'CL-111-06'> 'The Tune tone' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST take a Tune or level finding only on a live slice, with Auto
             off, no active QSO, no use under way, no message waiting with permission
             to transmit and an offset within txOffsetRange.
             A missing slice leaves refusal unchanged. A message due during a tune is
             refused with busy.
             An accepted tune waits for transmitAllowed and the transmitter twin's approval.
             A Tune without an offset and a level finding use the centre frequency.
             The tone keeps its frequency even if the station's Tx offset changes.
             Switching off or a halt cancels even a waiting tune. A refusal of its request,
             withdrawal of approval or the fixed time limit from AudioStarted also ends the
             tune, halts audio and releases the transmitter. */
        require 'CL-009-16' { in :>> transmit = transmit; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-111-022'> 'A Tune tone of the operator on the radio' {
        subject transmit : WsjtRustTransmit::Transmit;
        objective { verify 'CL-111-06'; }
    }

    requirement <'CL-111-11'> 'A Tune passed on to transmit' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST give the controls the outcome of SetTune and FindLevel through
             tuneOn, tuneRemainingSeconds and the two refusal values on tunePort.
             A start still queued at an emergency halt can be discarded by the shack.
             If the twin refuses the request before the tone starts, the controls see
             notApproved and the twin's reason. Switching off with no tune under way
             has no effect. */
        require 'CL-111-06' { in :>> transmit = transmit; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-111-12'> 'Each transmission and each tune given for the journal' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST give the shack one TransmitEnded with the cause for each
             transmission due and each Tune start or FindLevel received, even if refused.
             The journal gets TransmitStarted when approval arrives during an attempt.
             For a transmission it also gets the sent Message at AudioStarted.
             At HaltTransmitter a pending or running use ends as halted before the twin's
             refusal arrives. A refusal from the twin that ends a use carries its reason.
             A halt with nothing under way gives no TransmitEnded. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-10'> 'A text packed as WSJT-X packs it' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* Transmit MUST pack the QSO's text into the 77 bits of WSJT-X with receive's
             table of hashed callsigns, including the free text fallback where applicable.
             Receive gets the input text on successful packing, even if the frequency is
             refused, and the Message carries the packed text with hashed callsigns in angle
             brackets. If packing fails, transmit gives neither text nor waveform and
             reports packRefused. */
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md 1.8, 1.9"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-01'> 'FT8 and FT4 audio of a message' {
        subject transmit : WsjtRustTransmit::Transmit;
        doc /* For an approved transmission, transmit MUST give the transmitter twin the
             FT8 or FT4 Waveform as WSJT-X generates it, with tone zero at the Tx offset
             less the approved shift. After successful packing, a lowest played tone outside
             txOffsetRange gives frequencyOutOfRange and no waveform. */
        require 'CL-009-10' { in :>> transmit = transmit; }
        @FollowsSource { reference = "WSJT-X at the behaviour baseline, Protocol.md part 2"; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-001'> 'A message as FT8 or FT4 audio' {
        subject transmit : WsjtRustTransmit::Transmit;
        objective { verify 'CL-009-01'; verify 'CL-009-10'; }
    }

    verification <'TC-111-024'> 'A message sent once or stopped in time' {
        subject transmit : WsjtRustTransmit::Transmit;
        objective {
            verify 'CL-111-01';
            verify 'CL-009-02';
            verify 'CL-009-03';
            verify 'CL-009-16';
            verify 'CL-009-10';
            verify 'CL-009-01';
            verify 'CL-111-12';
        }
    }

    verification <'TC-111-025'> 'A Tune or level finding taken, refused or stopped' {
        subject transmit : WsjtRustTransmit::Transmit;
        objective {
            verify 'CL-111-01';
            verify 'CL-111-06';
            verify 'CL-111-11';
            verify 'CL-009-16';
            verify 'CL-111-12';
        }
    }
}
