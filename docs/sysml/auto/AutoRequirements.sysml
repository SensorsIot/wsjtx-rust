package WsjtRustAutoRequirements {
    doc /* The rules of Auto and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-039-22'> 'Auto switched on' {
        subject auto : WsjtRustAuto::Auto;
        doc /* When switched on, Auto MUST start with no counts and no waiting choice and leave any
             QSO or CQ in progress alone. It gives only CallStation and StartCQ over startPort,
             never HaltQSO. The QSO judges each RankedList before Auto acts on the QSO's state
             and counts. */
        require WsjtRustQSORequirements::'CL-111-02' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-35'> 'What the operator cannot do while Auto is on' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While Auto is on, the owners MUST refuse changes to that station's band,
             OperatingMode, strategy selection, special activity, log fields and ignore list. The
             operator and agent cannot clear its alerts, start Tune or request level finding. Auto
             at any station blocks contest selection or end, radio settings changes and callsign
             changes across the shack.
             Double-clicks go to Auto, and so does Tx=Rx ('CL-097-16'). StationUI holds back CQ
             and Free, and receive and transmit ignore waterfall offset requests without a
             refusal item. Halt QSO, emergency halt, Tune off, Auto off and the other permitted
             acts of 'CL-119-09' remain available. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-039-34'> 'Auto\'s status given' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While on, Auto MUST give the controls its current status over autoStatusPort. The
             station supplies autoOn and the reason for switching off ('CL-081-01'). */
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-097-11' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        require 'CL-039-37' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-37'> 'The station the operator chooses comes before Auto\'s next choice' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Auto MUST call the station the operator double-clicks in either list before its own
             choice, even without a rank or in a retry pause. It calls at once, including during
             CQ, an unanswered QSO or a waiting answer to a repeat, unless a wait reason applies,
             the other station has answered or Auto awaits QSOEnded. A choice held through a
             halted end waits for a new complete list.
             Auto keeps at most one waiting choice and calls it as soon as conditions allow.
             Choosing the station that has already answered or a message with no callable station
             leaves the choice intact. Another accepted choice takes its place, and Cancel,
             Halt QSO or switching Auto off clears it.
             A message with no callable station gets stationNotCallable. An immediate refusal
             goes back to the sender as StartRefused. A refusal after waiting stays in nextStation
             until cleared or superseded, with no automatic retry of the choice. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-38'> 'What Auto did, and why, given for the journal' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Auto MUST give the shack each start request with its reason and outcome, changes of
             waitReason and the reasons a chosen station waits or is dropped. On journalPort a
             change in what the station awaits gives another NextStationWaits. A refused start
             gives AutoStart without a separate drop. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-063'>
    'A station double-clicked while Auto is on comes before Auto\'s next choice'
    {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-039-37' { subject :>> auto = station.auto; }
            verify 'CL-039-05' { subject :>> auto = station.auto; }
            verify 'CL-039-36' { subject :>> auto = station.auto; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = station.qso; }
        }
    }

    verification <'TC-039-064'>
    'A chosen station that repeats its report is worked and logged once'
    {
        subject shack : WsjtRustShack::Shack;
        objective {
            verify 'CL-039-37' { subject :>> auto = shack.stations.auto; }
            verify WsjtRustQSORequirements::'CL-010-02' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = shack.stations.qso; }
        }
    }

    requirement <'CL-039-05'> 'Auto calls the station in the top line of the list' {
        subject auto : WsjtRustAuto::Auto;
        doc /* For its own choice while idle, Auto MUST use the decoded message of the first
             RankedMessage if that row has a rank. A refusal gives no second choice from that
             list. While a WaitReason applies, Auto starts nothing and suspends the CQ wait and
             pause. While startPort.answerWaiting is true Auto is not idle: it makes no choice of
             its own, neither a call nor a CQ, and suspends the CQ wait and pause as well.
             Auto acts on complete lists and ignores another list for the last period taken, except
             at a QSO end. After QSOEnded it can use the list for the named period, including the
             new order from ranking, or a later list if that one is missing. Without a named period
             it waits for a new list for its own choice. */
        require 'CL-098-08' { in :>> auto = auto; }
        require 'CL-039-36' { in :>> auto = auto; }
        require 'CL-039-37' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-004'> 'Auto calls the station in the top line' {
        subject auto : WsjtRustAuto::Auto;
        objective { verify 'CL-039-05'; }
    }

    verification <'TC-039-062'> 'Auto works the top line, one QSO after another' {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-039-05' { subject :>> auto = station.auto; }
            verify 'CL-097-08' { subject :>> auto = station.auto; }
            verify 'CL-039-36' { subject :>> auto = station.auto; }
            verify WsjtRustQSORequirements::'CL-010-11' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-28' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-45' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-46' { subject :>> qso = station.qso; }
            verify WsjtRustStationRequirements::'CL-081-01';
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = station.qso; }
            verify WsjtRustRankingRequirements::'CL-039-39' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-063-04' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-02' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-03' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-15' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-124-02' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustShackLogRequirements::'CL-085-03' {
                subject :>> shackLog = (station.that as WsjtRustShack::Shack).shackLog; }
        }
    }

    requirement <'CL-098-08'> 'Auto waits when it cannot work the contest' {
        subject auto : WsjtRustAuto::Auto;
        doc /* With a contest selected, Auto MUST report noQSOExchange if the required QSO exchange
             is missing or unusable and no earlier WaitReason applies. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-36'> 'Auto leaves a station for one that calls the station' {
        subject auto : WsjtRustAuto::Auto;
        doc /* If the first RankedMessage has a rank and comes from a different station calling the
             shack, Auto MUST request CallStation while the current station has yet to answer,
             counting this list. A wait reason or a current station chosen by the operator prevents
             the switch. A station being called when Auto is switched on counts as chosen by the
             operator. The switch does not count as giving up the station. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-08'> 'Auto transmits CQ when idle' {
        subject auto : WsjtRustAuto::Auto;
        doc /* With cqWhenIdle on, Auto MUST request StartCQ after cqWaitPeriods idle lists with
             nothing to call, subject to the CQ pause. If the QSO refuses, Auto tries again on the
             next eligible list with nothing to call. During CQ, Auto calls from the list as when
             idle but only on receive parity. */
        require 'CL-097-11' { in :>> auto = auto; }
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-11'> 'The CQ pause' {
        subject auto : WsjtRustAuto::Auto;
        doc /* After cqCallsMade, Auto MUST observe the configured CQ pause in place of the usual
             wait when cqQuietPeriods is positive. The pause holds back only CQ, so Auto can still
             call a station answering the last CQ. A QSO ends the pause. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-09'> 'The Tx offset choice' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Except in the Hound, Auto MUST use TxOffsetChoice ('CL-010-47') for its CQ and moves
             even with Hold Tx on. It requests a change from transmit only if the chosen Tx offset
             differs, leaving the Rx offset alone. With no candidate it retains the last choice. */
        require WsjtRustQSORequirements::'CL-010-47' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-05'>
    'Auto moves its Tx offset between unanswered calls and off its other station'
    {
        subject auto : WsjtRustAuto::Auto;
        doc /* Before the first progress, Auto MUST use the QSO's counts and the applicable
             moveEvery setting to decide when to seek a new Tx offset between unanswered calls. In
             a receive period without progress it also seeks a move if the Tx offset lacks
             clearance from the other station's signals, even after earlier progress. Both use
             'CL-039-09'. */
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-13'> 'Auto moves off another station on its Tx offset' {
        subject auto : WsjtRustAuto::Auto;
        doc /* During CQ or a QSO, Auto MUST seek a move under 'CL-039-09' for the next
             transmission when a signal from outside the QSO overlaps the Tx offset on receive
             parity. Progress on that list or a report from the other station that it hears the
             shack clearly prevents this move. A move leaves a transmission on the air undisturbed.
             */
        require 'CL-097-05' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-16'> 'Auto keeps the Tx offset of Tx=Rx for its station or CQ' {
        subject auto : WsjtRustAuto::Auto;
        doc /* At KeepTxOffset, Auto MUST ask transmit for the given Tx offset and make no Tx
             offset choice of its own until its work with the station it calls or works has ended
             or, during its CQ, until a station answers or the CQ ends. Until then this goes
             before 'CL-097-05' and 'CL-097-13'.
             While Auto neither calls or works a station nor calls CQ, it asks once and keeps
             nothing. In the Hound, or for a frequency outside TxOffsetRange, the request changes
             nothing. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    verification <'TC-039-073'> 'Tx=Rx under Auto holds for this station' {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-097-16' { subject :>> auto = station.auto; }
            verify WsjtRustTransmitRequirements::'CL-009-03' {
                subject :>> transmit = station.transmit; }
        }
    }

    verification <'TC-039-069'> 'Auto leaves an unanswered call for a station calling the shack' {
        subject auto : WsjtRustAuto::Auto;
        objective { verify 'CL-039-36'; }
    }

    verification <'TC-039-070'> 'Auto moves between calls and off an occupied Tx offset' {
        subject auto : WsjtRustAuto::Auto;
        objective {
            verify 'CL-039-09';
            verify 'CL-097-05';
            verify 'CL-097-13';
            verify 'CL-097-16';
        }
    }
}
