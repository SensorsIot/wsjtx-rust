package WsjtRustAutoRequirements {
    doc /* The rules of Auto and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-039-22'> 'Auto switched on' {
        subject auto : WsjtRustAuto::Auto;
        doc /* When switched on, Auto MUST begin the CQ wait from its start, without a CQ pause
             ('CL-097-08', 'CL-097-11'), and leave any QSO or CQ in progress alone. For its moves
             by 'CL-097-05' it goes on with the UnansweredCalls already made to the QSO's
             OtherStation, as if it had been on for all of them. With LeaveMode calls the
             moveEvery value that applies when Auto is switched on holds for all of them; with LeaveMode contest they
             stand in the change points of the QSO ('CL-010-45').
             It gives only CallStation and StartCQ over startPort, never HaltQSO. The QSO judges
             each RankedList before Auto acts on the QSO's state and counts. */
        require WsjtRustQSORequirements::'CL-111-02' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-35'> 'What the operator cannot do while Auto is on' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While Auto is on, the owners MUST refuse changes to that OwnStation's band,
             OperatingMode, strategy selection, special activity, log fields and ignore list. The
             operator and agent cannot clear its alerts, start Tune or request LevelFinding. Auto
             at any OwnStation blocks contest selection or end, RadioSettings changes and callsign
             changes across the shack.
             DoubleClicks go to Auto. StationUI holds back CQ and each request for an offset from
             the waterfall but those of 'FR-059', and receive ignores waterfall offset requests
             without a refusal item. Tx=Rx, Free, Shift-click, row selection, Halt QSO, emergency
             halt, Tune off, Auto off and the other permitted acts of 'CL-119-09' remain
             available. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-34'> 'Auto\'s status given' {
        subject auto : WsjtRustAuto::Auto;
        doc /* While on, Auto MUST give the controls its current status over autoStatusPort. The
             OwnStation supplies autoOn and the reason for switching off ('CL-081-01'). */
        require 'CL-039-05' { in :>> auto = auto; }
        require 'CL-097-11' { in :>> auto = auto; }
        require 'CL-039-09' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-37'> 'The operator\'s choice passed on by Auto' {
        subject auto : WsjtRustAuto::Auto;
        doc /* For a DoubleClick ('FR-044') Auto MUST give the QSO a CallStation, whatever runs,
             while a WaitReason applies too and whatever the class of the OtherStation. It gives a
             refusal back to the sender as StartRefused at once and does not try the choice
             again. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-38'> 'What Auto did, and why, given for the journal' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Auto MUST give the shack each start request with its reason and outcome and each
             change of waitReason. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-063'> 'An OtherStation double-clicked while Auto is on is called at once' {
        subject ownStation : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-039-37' { subject :>> auto = ownStation.auto; }
            verify 'CL-039-05' { subject :>> auto = ownStation.auto; }
            verify 'CL-039-36' { subject :>> auto = ownStation.auto; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = ownStation.qso; }
        }
    }

    verification <'TC-039-064'>
    'A chosen OtherStation that repeats its report is worked and logged once'
    {
        subject shack : WsjtRustShack::Shack;
        objective {
            verify 'CL-039-37' { subject :>> auto = shack.ownStations.auto; }
            verify WsjtRustQSORequirements::'CL-010-02' { subject :>> qso = shack.ownStations.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = shack.ownStations.qso; }
        }
    }

    requirement <'CL-039-05'> 'What Auto takes from the RankedList by its own choice' {
        subject auto : WsjtRustAuto::Auto;
        doc /* For its own choice while idle ('FR-045', 'FR-046'), Auto MUST use the decoded
             message of the first RankedMessage if its class is one of 'FR-046'. A refusal gives no
             second choice from that list. While a WaitReason applies, Auto starts nothing by its
             own choice and suspends the CQ wait and pause; under offBand alone it still calls an
             OtherStation of class 0 ('FR-064'), when idle, during a CQ and, as 'CL-039-36' allows,
             during a QSO.
             Auto acts on complete lists and ignores another list for the last period taken, except
             at a QSO end. After QSOEnded it can use the list for the named period, including the
             new order from ranking, or a later list if that one is missing. Without a named period
             it waits for a new list for its own choice. */
        require 'CL-098-08' { in :>> auto = auto; }
        require 'CL-039-36' { in :>> auto = auto; }
        require 'CL-039-37' { in :>> auto = auto; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-004'> 'Auto calls the OtherStation in the top line' {
        subject auto : WsjtRustAuto::Auto;
        objective { verify 'CL-039-05'; }
    }

    verification <'TC-039-062'> 'Auto works the top line, one QSO after another' {
        subject ownStation : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-039-05' { subject :>> auto = ownStation.auto; }
            verify 'CL-097-08' { subject :>> auto = ownStation.auto; }
            verify 'CL-039-36' { subject :>> auto = ownStation.auto; }
            verify 'CL-039-37' { subject :>> auto = ownStation.auto; }
            verify WsjtRustQSORequirements::'CL-010-03' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-11' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-28' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-45' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-46' { subject :>> qso = ownStation.qso; }
            verify WsjtRustStationRequirements::'CL-081-01';
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = ownStation.qso; }
            verify WsjtRustRankingRequirements::'CL-039-39' {
                subject :>> ranking = ownStation.ranking; }
            verify WsjtRustQSORequirements::'CL-010-55' { subject :>> qso = ownStation.qso; }
            verify WsjtRustRankingRequirements::'CL-039-40' {
                subject :>> ranking = ownStation.ranking; }
            verify WsjtRustRankingRequirements::'CL-042-01' {
                subject :>> ranking = ownStation.ranking; }
            verify WsjtRustRankingRequirements::'CL-042-09' {
                subject :>> ranking = ownStation.ranking; }
            verify WsjtRustRankingRequirements::'CL-063-04' {
                subject :>> ranking = ownStation.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-02' {
                subject :>> ranking = ownStation.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-03' {
                subject :>> ranking = ownStation.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-15' {
                subject :>> ranking = ownStation.ranking; }
            verify WsjtRustShackLogRequirements::'CL-085-03' {
                subject :>> shackLog = (ownStation.that as WsjtRustShack::Shack).shackLog; }
        }
    }

    requirement <'CL-098-08'> 'Auto waits when it cannot work the contest' {
        subject auto : WsjtRustAuto::Auto;
        doc /* With a contest selected, Auto MUST report noQSOExchange if the required QSO exchange
             is missing or unusable and no earlier WaitReason applies. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-36'> 'Auto\'s change from the QSO\'s OtherStation to a waiting caller' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Outside the Hound, only while QSOCounts::qsoStage is beforeRunningQSO ('CL-010-56',
             'FR-043'), when the QSO's OtherStation brought nothing new (QSOCounts::nothingNew) and
             the first RankedMessage is of class 0 ('FR-064'), Auto MUST request CallStation for its
             sender ('FR-045'), also where the present OtherStation is stronger or was chosen by the
             operator. Which WaitReason holds this back stands in 'CL-039-05'. The switch does not
             count as giving up the OtherStation. */
        require WsjtRustQSORequirements::'CL-010-56' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-08'> 'The wait before Auto\'s CQ and the calls during it' {
        subject auto : WsjtRustAuto::Auto;
        doc /* For 'FR-047' Auto MUST request StartCQ after cqWaitPeriods idle lists with nothing to
             call, subject to the CQ pause. If the QSO refuses, Auto tries again on the next
             eligible list with nothing to call. During CQ, Auto calls from the list as when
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
             call an OtherStation answering the last CQ. A QSO ends the pause. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-09'> 'Auto\'s moves of the Tx offset into a FreeSlot' {
        subject auto : WsjtRustAuto::Auto;
        doc /* Except in the Hound, Auto MUST make its moves of 'FR-059', those for its CQ among
             them, by TxOffsetChoice ('CL-010-47') and leave the Rx offset alone. Without a choice
             the Tx offset and the last choice stay. When working an OtherStation, Auto supplies to
             the choice the OtherStation's signals in his newest known period. While
             startPort.txOffsetKept is true Auto makes no Tx offset choice.
             Auto judges and chooses by the FreeSlotStatus of the receive parity opposite the own
             parity of the QSO or CQ the transmission belongs to ('CL-065-01'), at a start already
             by the own parity which that start gives ('CL-010-11'). */
        require WsjtRustQSORequirements::'CL-010-47' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        require WsjtRustReceiveRequirements::'CL-065-01' {
            in :>> receive = (auto.that as WsjtRustShack::OwnStation).receive; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-05'>
    'When Auto seeks a new Tx offset because the OtherStation does not answer'
    {
        subject auto : WsjtRustAuto::Auto;
        doc /* For 'FR-059', only while the QSO's qsoStage is beforeRunningQSO ('CL-010-56'), Auto
             MUST use the QSO's counts and the applicable moveEvery setting to decide when to seek
             a new Tx offset under 'CL-039-09' between UnansweredCalls. */
        require 'CL-039-09' { in :>> auto = auto; }
        require WsjtRustQSORequirements::'CL-010-56' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-097-13'> 'When Auto seeks a new Tx offset because its own is in no FreeSlot' {
        subject auto : WsjtRustAuto::Auto;
        doc /* For 'FR-059', only during a CQ or while the QSO's qsoStage is beforeRunningQSO
             ('CL-010-56'), Auto MUST seek a move under 'CL-039-09' for the next transmission when
             the Tx offset is not in a FreeSlot ('CL-010-47'). This holds from the first
             transmission of the CQ or the QSO on, also where the operator chose the OtherStation.
             While the Tx offset is in a FreeSlot, this requirement moves nothing.
             Without the FreeSlotStatus of 'CL-039-09' Auto cannot judge this and moves nothing
             for it. A move leaves a transmission on the air undisturbed. */
        require 'CL-039-09' { in :>> auto = auto; }
        require WsjtRustQSORequirements::'CL-010-56' {
            in :>> qso = (auto.that as WsjtRustShack::OwnStation).qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-070'>
    'Without a FreeSlot to move into Auto leaves the Tx offset, also when a move is due'
    {
        subject auto : WsjtRustAuto::Auto;
        objective {
            verify 'CL-039-09';
            verify 'CL-039-22';
            verify 'CL-097-05';
            verify 'CL-097-13';
        }
    }
}
