package WstxMessageChoice {
    private import ScalarValues::*;
    private import WstxQsoPart::QSOService;
    private import WstxQsoControl::Tx4Form;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* What a QSO transmits: its six messages, the SignalReport, the operator's edits, the
         messages under a special activity and with a nonstandard callsign. */

    requirement <'CL-010-12'> 'The six messages of a QSO' {
        subject qso : QSOService;
        in ref backend : WstxShack::Backend;
        doc /* qso MUST give each QSO its six messages when it is prepared, and the OwnCQ its
             messages when it starts, and set a message, the SignalReport, the Tx4 form, Tx1
             skipped or the message due when a command asks for it.
             The six messages of a QSO with the OtherStation DX, from the profile's callsign MY
             with its grid's first four characters GRID: Tx1 "DX MY GRID", Tx2 "DX MY
             report", Tx3 "DX MY R report", Tx4 "DX MY RRR" or "DX MY RR73" (written R-12
             for R and -12), Tx5 "DX MY 73", Tx6 "CQ MY GRID", with the CQ word of the
             activity in force after CQ (WstxSpecialActivities::ActivityInForce). The OwnCQ
             has Tx6, and a Tx5 only while the operator has given it a free text.
             The activity in force changes them. Under naVHF and arrlDigi the CQ word is TEST,
             under wwDigi WW, and the QSOExchange is the grid: Tx2 "DX MY GRID", Tx3 "DX MY R
             GRID". Under fieldDay the CQ word is FD and under rtty RU; Tx2 "DX MY QSOExchange"
             and Tx3 "DX MY R QSOExchange" with QSOConfig::qsoExchange: under fieldDay the
             transmitter count from 1 to 32 with the class A to F and the ARRL or RAC section,
             written in capitals with one space ("1A EMA"); under rtty the state or province,
             or DX or # for the serial, or a fixed serial from 0001 to 7999, transmitted as "5n9"
             with n from the SignalReport and the Multiplier or the serial
             (WstxSpecialActivities::'CL-085-03'). Under euVHF the CQ word is TEST, Tx6 and Tx1
             carry the first four grid characters, Tx2 is "<DX> <MY> 5nSSSS LOCATOR6" and
             Tx3 "<DX> <MY> R 5nSSSS LOCATOR6", with the serial of CL-085-03 up to 2047;
             euVHF needs a profile grid of 6 characters (profileIncomplete), a callsign of
             at most 11 characters and the two callsigns of a QSO together at most 16
             (invalidCallsign): refusals of a preparation (WstxStandardQso::'CL-010-01') and of
             SetSignalReport and SetTx4 while such a QSO is in progress. The digit n of 5n9 and
             of 5n is the SignalReport plus 36, divided by 6 and cut to a whole number, at
             least 2 and at most 9. Under fieldDay or rtty without a QSOExchange no message set
             can be made.
             In FT4 under rtty a CallStation (not the preparation of Call 1st) prepared within
             TUWindow::lastTransmissionS of the last transmission's start and within
             TUWindow::lastRr73S of the last counted RR73 of the previous OtherStation makes
             Tx3 "TU; " followed by its text.
             One of the two callsigns of a QSO may be nonstandard or compound. The nonstandard
             callsign is written in full and the other in angle brackets where WSJT-X does: a
             nonstandard OtherStation DX gets Tx1 "<DX> MY GRID", Tx2 "<DX> MY report", Tx3 "<DX>
             MY R report", Tx4 "DX <MY> RRR", Tx5 "DX <MY> 73"; a nonstandard own callsign MY gets
             Tx1 "<DX> MY", Tx2 "DX <MY> report", Tx3 "DX <MY> R report", Tx4 "<DX> MY RRR",
             Tx5 "<DX> MY 73" and Tx6 "CQ MY" without the grid. With both callsigns nonstandard
             no message set can be made. Under fieldDay and rtty Tx2 and Tx3 write the callsigns
             so too, with the QSOExchange after them, and go out in the form WSJT-X's packer
             gives them (WstxMessageEncode::'CL-009-10'). Every text qso
             makes or takes is asked of modes (WstxModeProcessing::PackProcessing), and qso
             keeps it as modes will transmit it (PackedMessage::normalizedText), so that the
             operator sees each message as it goes on the air before it is transmitted; a text modes
             refuses cannot be made. qso takes the PackAnswer or the PackRefusal that names that
             PackRequest.
             A change of the activity in force (WstxSpecialActivities::'CL-024-06') makes the
             messages of the QSO in progress and of the OwnCQ anew at once; where they
             cannot be made (EU VHF), the QSO keeps its messages and the next preparation
             is refused with the refusals of euVHF.
             A change of the profile's callsign or grid makes the messages of the next
             preparation and CQ start; the messages a QSO holds stay.
             SetSignalReport: within SignalReportRange, else invalidSignalReport; Tx2, Tx3 and Tx4
             of the QSO are made anew with it; Tx1, Tx5 and Tx6 keep their texts. It is also
             the SignalReport of the next OtherStation by entry.
             SetTx4: it needs a QSO (noQSO); FT4 has rr73 only (outOfRange, field
             form); Tx2 to Tx4 are made anew.
             Tx1 is skipped while SetTx1Skip is on or a contest activity other than euVHF is
             in force (WstxSpecialActivities::'CL-085-03' names the contest activities), and
             never under hound: then a preparation that gives Tx1 gives Tx2
             (WstxStandardQso::'CL-010-01'), and a Tx1 chosen gives Tx2. SetTx1Skip switched on
             while Tx1 is due makes Tx2 due (replying becomes signalReport).
             EditMessage: it needs a QSO or the OwnCQ (noQSO); a text that modes packs is kept
             as modes will transmit it (PackedMessage::normalizedText): one that fits no other
             family goes out as its first FreeText::maxCharacters characters of free text
             (WstxMessageEncode::'CL-009-10'); a text modes refuses is invalidMessage.
             ChooseNext: it needs a QSO or the OwnCQ (noQSO); a MessageSlot without text is
             invalidMessage; Tx1 while skipped gives Tx2. Tx6 while a QSO is in progress waits
             as a StartCQ (WstxQsoTransmit::'CL-111-02'). Otherwise the message due becomes that
             MessageSlot and the offer is cleared. On a cancelled QSO, and with Tx6 on a
             completed QSO, ChooseNext sets the message due only and the state stays; on every
             other QSO the state follows the message due (WstxStandardQso::'CL-010-02'). It
             transmits nothing by itself, but for a Tx6 that waits.
             ChooseNext of Tx1 to Tx5 on a completed QSO takes it up again: its state follows
             the message due, and when it completes again it is not handed over again
             (WstxStandardQso::'CL-085-02'): its first LogRecord stays as it is, and the
             contest serial is not counted again (WstxSpecialActivities::'CL-085-03').
             A preparation of the same OtherStation keeps the Tx4 form and every text already
             transmitted (WstxStandardQso::'CL-010-01').
             A free-text Tx5 on the OwnCQ is transmitted once and ends the OwnCQ at the outcome
             started of that transmission: it goes to idle, and nothing is handed over.
             In FT4 Tx4 is always RR73.
             Tx5 offers the shack's Tx macros (QSOShared::macros).
             While a contest is in force, Tx6 carries the contest's CQ word.
             The refusals, each list in this order; the first that applies is the answer.
             SetSignalReport: invalidSignalReport; the refusals of euVHF. SetTx4: noQSO;
             outOfRange (the form); the refusals of euVHF. ChooseNext: stateConflict (a Hound's
             MessageSlot, WstxSpecialActivities::'CL-024-04'); noQSO; invalidMessage.
             EditMessage: noQSO; invalidMessage. Every pair of neighbours can both apply. */
        require WstxMessageEncode::'CL-009-10' { in :>> operatingModes = backend.operatingModes; }
        assume WstxSpecialActivities::'CL-024-06' {
            in :>> qso = qso; in :>> backend = backend; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the standard messages Tx1 to Tx6 "
                + "and their SignalReport";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: the special operations NA VHF, "
                + "WW Digi, ARRL Digi, ARRL Field Day, RTTY Roundup and the EU VHF Contest "
                + "message, the section and QSOExchange tables";
        }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow.cpp genStdMsgs, "
                + "the RS of the 77-bit messages, and compound and nonstandard callsigns";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def SignalReportRange {
        doc /* The SignalReport: from minimumDb to maximumDb, written with its sign and two
             digits (-05, +03, +00). */
        attribute minimumDb : Integer = -50;
        attribute maximumDb : Integer = 49;
        attribute startDb : Integer = -15 {
            doc /* The SignalReport at station start, for an OtherStation entered by
                 callsign. */ }
    }
    attribute def TUWindow {
        doc /* The times within which a message to the next OtherStation begins with the
             thanks to the previous one. */
        attribute lastTransmissionS : Integer = 15 {
            doc /* The time from the start of the last transmission within which a
                 CallStation transmits "TU; ". */ }
        attribute lastRr73S : Integer = 3 {
            doc /* The time from the last counted RR73 of the previous OtherStation within which a
                 CallStation transmits "TU; ". */ }
    }
    attribute def TxFourDefault {
        doc /* The Tx4 form a new QSO gets in each OperatingMode. */
        attribute ft8 : Tx4Form = Tx4Form::rrr;
        attribute ft4 : Tx4Form = Tx4Form::rr73;
    }

    verification <'TC-007-016'> 'The six messages' {
        subject qso : QSOService;
        @CaseLevel { level = 1; }
        enum def MessageCommand {
            enum none; enum setSignalReport; enum setTx4; enum setTx1Skip; enum editMessage;
            enum chooseNext;
            enum chooseNextOnEnded {
                doc /* Stands for ChooseNext on a cancelled QSO and of Tx6 on a completed QSO,
                     which change the message due alike while the state stays. */ }
            enum chooseNextTakesUp {
                doc /* Needs a completed QSO and a MessageSlot from Tx1 to Tx5: it is taken up
                     again, its state follows the message due. */ }
            enum chooseNextTx6 {
                doc /* Needs a QSO in progress: it waits as a StartCQ, the QSO kept. */ }
            enum profileCallsignChanged;
            enum activityChanged { doc /* The messages of the QSO made anew at once. */ }
            enum changedCannotMake {
                doc /* Needs a QSO whose messages the new activity cannot make: they
                     stay. */ }
        }
        enum def MessageActivity {
            enum none;
            enum gridTest { doc /* Stands for naVHF and arrlDigi, whose words are alike. */ }
            enum wwDigi; enum fieldDay; enum rttyState;
            enum rttySerial { doc /* Stands for a fixed serial, whose message is alike. */ }
            enum euVHF;
            enum rttyTu { doc /* Needs FT4 and a CallStation within TUWindow. */ }
        }
        enum def CallsignForm {
            enum 'standard';
            enum otherStationNonstandard;
            enum ownNonstandard;
        }
        enum def MessageOtherStation { enum present; enum ownCQ; }
        enum def Tx1Skipped {
            enum notSkipped { doc /* Stands for euVHF, which keeps Tx1 alike. */ }
            enum bySetting;
            enum byContestActivity;
            enum houndWithSetting { doc /* Needs SetTx1Skip on: a Hound keeps Tx1. */ }
        }
        in tx1Skipped : Tx1Skipped default Tx1Skipped::notSkipped {
            ref varies :> qso.operations.setTx1Skip.enabled;
            ref variesToo :> qso.operations.context.config.activity; }
        in activity : MessageActivity default MessageActivity::none {
            ref varies :> qso.operations.context.config.activity;
            ref variesToo :> qso.operations.context.config.qsoExchange; }
        in callsignForm : CallsignForm default CallsignForm::'standard' {
            ref varies :> qso.operations.enterCallsign.callsign;
            ref variesToo :> qso.operations.context.callsign; }
        in command : MessageCommand default MessageCommand::none {
            ref varies :> qso.operations.setSignalReport; ref variesToo :> qso.operations.setTx4;
            ref variesAlso :> qso.operations.setTx1Skip;
            ref variesAsWell :> qso.operations.editMessage;
            ref variesFurther :> qso.operations.chooseNext;
            ref variesMore :> qso.operations.context.callsign;
            ref variesAgain :> qso.activity; }
        in operatingMode : OperatingMode :> qso.operations.context.operatingMode
            default OperatingMode::ft8;
        in otherStation : MessageOtherStation default MessageOtherStation::present {
            ref varies :> qso.operations.callStation; ref variesToo :> qso.operations.startCQ; }
        objective { verify 'CL-010-12'; }
    }
}
