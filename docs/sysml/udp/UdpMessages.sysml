package WstxUdpMessages {
    private import ScalarValues::*;
    private import WstxUdpPart::UDPService;
    private import WstxModeProcessing::OperatingMode;
    private import WstxQsoControl::Activity;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxCaseLevel::CaseLevel;

    doc /* What udp sends to the UDPTargets of the WSJT-X UDP protocol and when, and what it
         puts into each field. */

    requirement <'CL-040-07'> 'The station\'s status in Status' {
        subject udp : UDPService;
        in ref backend : WstxShack::Backend;
        doc /* While udp runs (WstxUdpSender::UDPSending, running), udp MUST give each open
             UDPTarget that selects status the station's status in Status when udp starts to
             run and whenever a field of it changes, and at no other time, so that the logging
             program there learns every change at once (StatusFields).
             When udp starts to run (WstxUdpSender::UDPSending), each link that opens with it
             gets Status after its first Heartbeat (WstxUdpSender::UDPTargetLink). A link that
             opens later gets Status at the next change, as in the source.
             A field changes with a UDPStationContext the supervisor gives
             (WstxStationAuthority::'CL-005-08'), and with a ReceiveReadiness Rx control gives on
             decodedMessages (WstxLiveReceive::'CL-006-02') whose decoding differs from the one
             before. So Status goes at the start and at the end of each DecoderRun. A
             UDPStationContext or a ReceiveReadiness that leaves every field of Status as it
             was sends no Status. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxLiveReceive::'CL-006-02' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def StatusFields {
        doc /* What udp puts into each field of Status.
             Dial Frequency (Hz): UDPStationContext::dialFrequencyHz, else selectionHz,
             else 0.
             Mode and Tx Mode: FT8 or FT4, by UDPStationContext::operatingMode.
             DX call and DX grid: otherCallsign and otherGrid, else empty.
             Report: signalReportDb written as a plain number: "-9", "3", "0".
             Tx Enabled: txEnabled. Transmitting: transmitting.
             Decoding: ReceiveReadiness::decoding of the last ReceiveReadiness on
             decodedMessages; false before the first.
             Rx DF and Tx DF: rxOffsetHz and txOffsetHz.
             DE call and DE grid: callsign and grid, else empty.
             Tx Watchdog: txWatchdogExpired.
             Special Operation Mode: the number Activity gives activity.
             Configuration Name: stationName as it is now.
             Tx Message: txMessage, else empty.
             Sub-mode is empty, Fast mode false, and Frequency Tolerance and T/R Period the
             value the source reads as not applicable. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: widgets/mainwindow.cpp, "
                + "statusUpdate, and Network/NetworkMessage.hpp (Status: Special Operation "
                + "Mode)";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-012-007'> 'The station\'s status sent in Status' {
        subject udp : UDPService;
        @CaseLevel { level = 1; }
        enum def StatusTrigger {
            enum decodingChanged;
            enum statusChanged {
                doc /* A UDPStationContext that changes a field of Status other than
                     Configuration Name. */ }
            enum stationRenamed {
                doc /* A UDPStationContext with another stationName: Configuration Name is the
                     new name. */ }
            enum noFieldChanged {
                doc /* A UDPStationContext or a ReceiveReadiness that changes no field of
                     Status. */ }
            enum udpStarts;
            enum startsBeforeReceive {
                doc /* Needs udp to start before Rx control gives its first ReceiveReadiness:
                     the Status of udp's start has Decoding false. */ }
            enum linkOpensLater;
        }
        enum def DialKnown { enum confirmed; enum selectionOnly; enum none; }
        enum def ReportSign { enum negative; enum positive; }
        enum def TransmissionPhase {
            enum off;
            enum enabled { doc /* txEnabled true, transmitting false. */ }
            enum transmitting { doc /* txEnabled and transmitting true. */ }
            enum watchdog { doc /* txEnabled false, txWatchdogExpired true. */ }
        }
        in trigger : StatusTrigger default StatusTrigger::decodingChanged {
            ref varies :> udp.decodedMessages.readiness; ref variesToo :> udp.control.context;
            ref variesAlso :> udp.control.configuration; }
        in dial : DialKnown default DialKnown::confirmed {
            ref varies :> udp.control.context.dialFrequencyHz;
            ref variesToo :> udp.control.context.selectionHz; }
        in qso : Boolean default false {
            ref varies :> udp.control.context.otherCallsign;
            ref variesToo :> udp.control.context.otherGrid; }
        in transmitted : Boolean default true { ref varies :> udp.control.context.txMessage; }
        in ownCallsign : Boolean default true {
            ref varies :> udp.control.context.callsign;
            ref variesToo :> udp.control.context.grid; }
        in operatingMode : OperatingMode default OperatingMode::ft8 {
            ref varies :> udp.control.context.operatingMode;
        }
        in activity : Activity default Activity::none {
            ref varies :> udp.control.context.activity; }
        in report : ReportSign default ReportSign::negative {
            ref varies :> udp.control.context.signalReportDb; }
        in transmission : TransmissionPhase default TransmissionPhase::off {
            ref varies :> udp.control.context.txEnabled;
            ref variesToo :> udp.control.context.transmitting;
            ref variesAlso :> udp.control.context.txWatchdogExpired; }
        objective { verify 'CL-040-07'; }
    }

    requirement <'CL-040-10'> 'Clear on a band change' {
        subject udp : UDPService;
        in ref backend : WstxShack::Backend;
        doc /* While udp runs (WstxUdpSender::UDPSending, running), when the band of the
             operating selection in the UDPStationContext the supervisor gives
             (WstxStationAuthority::'CL-005-08', UDPStationContext::selectionBand) becomes
             another band than the last one it named, udp MUST give each open UDPTarget that
             selects clear a Clear.
             While the selection names no band, the last band it named counts. The first
             band named after station start sends none.
             Every other change of the UDPStationContext sends no Clear: of the
             OperatingMode, of the frequency within the band. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @DiffersFromSource {
            what = "WSJT-X sends Clear whenever its Band Activity window is erased, by "
                + "the operator as well; the station sends it on a band change only, the rule "
                + "of 'CL-040-10': its Band Activity is a view of each browser page, of which "
                + "none, one or several are open, and what one page erases is not erased for "
                + "the station.";
        }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-012-010'> 'Clear sent on a band change' {
        subject udp : UDPService;
        @CaseLevel { level = 1; }
        enum def BandMove {
            enum same {
                doc /* A UDPStationContext that changes the OperatingMode or the frequency
                     within the band. */ }
            enum another;
            enum firstNamed;
            enum noneThenLast;
        }
        in band : BandMove default BandMove::same {
            ref varies :> udp.control.context.selectionBand; }
        objective { verify 'CL-040-10'; }
    }

    requirement <'CL-040-04'> 'Each DecodedMessage sent once' {
        subject udp : UDPService;
        in ref backend : WstxShack::Backend;
        doc /* While udp runs (WstxUdpSender::UDPSending, running), udp MUST send every
             DecodedMessage Rx control publishes on decodedMessages (WstxLiveReceive::'CL-007-01'),
             once and when Rx control publishes it, as a Decode to each open UDPTarget that
             selects decode (DecodeFields), except while Decodes are withheld
             (DecodesWithheld).
             Decodes are withheld from each change of the Dial Frequency (Hz) of Status
             (StatusFields) for DecodesWithheld::periodShare of the period of the
             OperatingMode the change comes with (WstxModeProcessing::OperatingModeFigures);
             the first value after station start is a change. A change comes with the latest
             UDPStationContext the supervisor gives (WstxStationAuthority::'CL-005-08'); a
             change while Decodes are withheld does not lengthen the time.
             A DecodedMessage published while Decodes are withheld is not sent, also not
             later. Udp sends the DecodedMessages in the order Rx control publishes them. */
        assume WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: widgets/mainwindow.cpp, "
                + "displayDialFrequency (no_decodes_to_UDP) and postDecode";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def DecodesWithheld {
        doc /* The time after a change of the Dial Frequency (Hz) of Status in which udp sends
             no Decode, so that a listening program takes no DecodedMessage of the dial before
             for one of the new dial. */
        attribute periodShare : Real = 0.6 {
            doc /* Its length as a share of the period: 9 s in FT8, 4.5 s in FT4. */ }
    }

    attribute def DecodeFields {
        doc /* What udp puts into each field of a Decode, from the DecodedMessage.
             New is true.
             Time is periodStartUTC as the time of day in UTC.
             snr is snrDb.
             Delta time (S) is DeltaTime.
             Delta frequency (Hz) is measuredOffsetHz rounded to a whole number of Hz, a half
             away from zero.
             Mode is "~" for FT8 and "+" for FT4: the OperatingMode of the ProcessingRequest
             whose DecoderRun found the DecodedMessage (ProcessingResult::request).
             Message is the DecodedMessage's text.
             Low confidence is lowConfidence. Off air is false. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: widgets/mainwindow.cpp, "
                + "postDecode, and Network/MessageClient.cpp, decode";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }
    attribute def DeltaTime {
        doc /* The DecodedMessage's dtSeconds rounded to one decimal, a tie away from zero,
             as a single-precision value; the field is the protocol's float, which the
             source serializes as a double. A magnitude below 0.05 gives 0. */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: widgets/mainwindow.cpp, "
                + "postDecode";
        }
    }

    verification <'TC-112-003'> 'Each DecodedMessage sent once as a Decode' {
        subject udp : UDPService;
        @CaseLevel { level = 1; }
        enum def PublishMoment {
            enum noDialChange;
            enum soonAfterDialChange {
                doc /* Needs a change of the Dial Frequency (Hz) of Status less than
                     DecodesWithheld::periodShare of the period before Rx control publishes the
                     DecodedMessage: not sent. */ }
            enum betweenShares {
                doc /* Needs the operatingMode ft4 and a change of the Dial Frequency (Hz) of
                     Status that comes with it 4.5 s to 9 s before Rx control publishes the
                     DecodedMessage: sent. */ }
            enum soonAfterStart {
                doc /* Needs a DecodedMessage published less than the share after udp's first
                     UDPStationContext: not sent. */ }
            enum secondChange {
                doc /* Needs a second change of the Dial Frequency (Hz) of Status while
                     Decodes are withheld, and a DecodedMessage published after the time of
                     the first change and before that of the second: sent. */ }
        }
        enum def DeltaTimeValue {
            enum tenths { doc /* A dtSeconds of whole tenths, such as 0.3. */ }
            enum negativeTie { doc /* -0.25: Delta time -0.3. */ }
            enum smallNegative { doc /* -0.04: Delta time 0. */ }
        }
        enum def OffsetValue {
            enum fraction { doc /* A measuredOffsetHz such as 1234.3: 1234. */ }
            enum half { doc /* 1234.5: 1235. */ }
        }
        in operatingMode : OperatingMode default OperatingMode::ft8 {
            ref varies :> udp.decodedMessages.decodedMessage.request.operatingMode;
            ref variesToo :> udp.control.context.operatingMode;
        }
        in moment : PublishMoment default PublishMoment::noDialChange {
            ref varies :> udp.control.context.dialFrequencyHz; }
        in deltaTime : DeltaTimeValue default DeltaTimeValue::tenths {
            ref varies :> udp.decodedMessages.decodedMessage.dtSeconds; }
        in offset : OffsetValue default OffsetValue::fraction {
            ref varies :> udp.decodedMessages.decodedMessage.measuredOffsetHz; }
        in lowConfidence : Boolean default false {
            ref varies :> udp.decodedMessages.decodedMessage.lowConfidence; }
        objective { verify 'CL-040-04'; }
    }

    requirement <'CL-112-05'> 'A logged QSO given to the UDPTargets' {
        subject udp : UDPService;
        in ref backend : WstxShack::Backend;
        doc /* While udp runs (WstxUdpSender::UDPSending, running), udp MUST send each
             LoggedQSO the log gives (WstxLogbook::'CL-010-04': the record of a QSO that
             has just become QSOLogged),
             once and when the log gives it, as QSO Logged and then Logged ADIF to each open
             UDPTarget that selects them, from its record (LoggedFields).
             When the operator asks for it (ResendNewestLogRecord, which the supervisor passes on
             control), udp gives the logbook's newest record again, as QSO Logged and then
             Logged ADIF to each open UDPTarget that selects them, for a program that missed a
             QSO when it was logged. The newest record is the last record of the logbook when
             he asks, whatever wrote it; a record that still waits to be saved is not one.
             For each ResendNewestLogRecord udp asks the log for that record with one
             ReadNewestLogRecord on newestRecord, and acts on the log's answer that names that
             read (WstxLogbook::'CL-010-23'): a NewestLogRecordAnswer with a record is sent,
             from
             that record, and answered by LogRecordResent; one without a record is answered by
             ResendFailed with ResendFailureReason::logbookEmpty, and a LogFailed by
             ResendFailed with ResendFailureReason::storageUnavailable; neither sends
             anything.
             Logged ADIF names the program WSTXRUST, the name the product's own ADIF field
             carries ('app_wstxrust_contact_id'), in its header (LoggedFields). */
        assume WstxLogbook::'CL-010-04' { in :>> log = backend.log; in :>> backend = backend; }
        require WstxLogbook::'CL-010-23' { in :>> log = backend.log; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def LoggedFields {
        doc /* What udp puts into QSO Logged and Logged ADIF. Both are made from one record
             of the logbook, so one record always gives the same two messages.
             Date & Time On: the record's start ('qso_date' and 'time_on'), in UTC.
             Date & Time Off: the record's end ('qso_date_off' and 'time_off'), in UTC; a
             record that lacks one of the two (WstxLogControl::LogRecord::'qso_date_off')
             gives its start: the field always has a valid date and time, as in the
             source.
             DX call, DX grid, Report sent, Report received, Tx power, Comments, My call
             and My grid: the record's 'call', 'gridsquare', 'rst_sent', 'rst_rcvd',
             'tx_pwr', 'comment', 'station_callsign' and 'my_gridsquare'; an absent field is
             empty.
             Tx frequency (Hz): the record's 'freq' in Hz, its digits after the sixth decimal
             left out, and 0 without one.
             Mode: the ADIF mode of the record (WstxLogControl::LogRecord::submode).
             Exchange sent and Exchange received: the record's 'stx_string' and
             'srx_string', the QSOExchange as it was transmitted and received
             (WstxStandardQso::'CL-085-02'); an absent field is empty.
             Name, Operator call and ADIF Propagation mode: the record's 'name', 'operator'
             and 'prop_mode'; an absent field is empty.
             After ADIF Propagation mode QSO Logged carries, as the source sends them,
             Satellite, Satellite mode and Rx frequency: the record's 'sat_name', 'sat_mode'
             and 'freq_rx'; an absent field is empty.
             Logged ADIF is a line feed, "<adif_ver:5>3.1.8", a line feed,
             "<programid:8>WSTXRUST", a line feed, "<EOH>", a line feed, the record's
             fields as the log writes them (WstxLogbook::ADIField), then " <EOR>". */
        @FollowsSource {
            reference = "WSJT-X at BehaviorBaseline: widgets/mainwindow.cpp, acceptQSO, "
                + "widgets/logqso.cpp, LogQSO::accept, and Network/MessageClient.cpp, "
                + "qso_logged and logged_ADIF";
        }
        @DiffersFromSource {
            what = "WSJT-X's Logged ADIF names WSJT-X as programid; the station's names "
                + "WSTXRUST, the rule of 'CL-112-05'. Its record carries the product's own "
                + "field 'app_wstxrust_contact_id', which the shack's logbook keeps with its "
                + "records (WstxLogbook::'CL-010-23').";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-112-005'> 'A logged QSO sent as QSO Logged and Logged ADIF' {
        subject udp : UDPService;
        @CaseLevel { level = 1; }
        enum def ExchangeFields {
            enum none { doc /* Neither 'stx_string' nor 'srx_string'. */ }
            enum both;
            enum sentOnly;
        }
        enum def RecordFields {
            enum complete {
                doc /* 'gridsquare', 'freq', 'tx_pwr', 'comment', 'operator' and 'prop_mode'
                     present. */ }
            enum sparse {
                doc /* 'gridsquare', 'freq', 'tx_pwr', 'comment', 'operator' and 'prop_mode'
                     absent. */ }
            enum imported {
                doc /* Needs the trigger resendCommand: a newest LogRecord taken from another
                     program's file, without 'qso_date_off' and 'time_off', whose 'freq' has
                     more than six decimals, with 'name', 'sat_name', 'sat_mode' and
                     'freq_rx'. */ }
        }
        enum def RecordMode {
            enum modeOnly;
            enum mfskWithSubmode;
            enum lowerCase {
                doc /* Needs the trigger resendCommand: a newest LogRecord taken from another
                     program's file whose 'mode' and 'submode' are mfsk and ft4. */ }
        }
        enum def SendTrigger { enum loggedQSO; enum resendCommand; }
        in qsoExchange : ExchangeFields default ExchangeFields::none {
            ref varies :> udp.logged.logged.record.'stx_string';
            ref variesToo :> udp.logged.logged.record.'srx_string'; }
        in recordMode : RecordMode default RecordMode::modeOnly {
            ref varies :> udp.logged.logged.record.mode;
            ref variesToo :> udp.logged.logged.record.submode;
            ref variesAlso :> udp.newestRecord.newest.record.mode;
            ref variesAsWell :> udp.newestRecord.newest.record.submode; }
        in fields : RecordFields default RecordFields::complete {
            ref varies :> udp.logged.logged.record.freq;
            ref variesToo :> udp.logged.logged.record.gridsquare;
            ref variesMore :> udp.logged.logged.record.'tx_pwr';
            ref variesAlso :> udp.newestRecord.newest.record.'qso_date_off';
            ref variesAsWell :> udp.newestRecord.newest.record.'time_off';
            ref variesFurther :> udp.newestRecord.newest.record.freq;
            ref variesLast :> udp.newestRecord.newest.record.'sat_name'; }
        in trigger : SendTrigger default SendTrigger::loggedQSO {
            ref varies :> udp.logged.logged; ref variesToo :> udp.control.resend; }
        assert constraint importedNeedsResend {
            fields != RecordFields::imported or trigger == SendTrigger::resendCommand }
        assert constraint lowerCaseNeedsResend {
            recordMode != RecordMode::lowerCase or trigger == SendTrigger::resendCommand }
        objective { verify 'CL-112-05'; }
    }
}
