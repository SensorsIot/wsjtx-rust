package WsjtRustQSORules {
    doc /* The rules of the QSO, each in this one place. A requirement of a part names the rule by
           its identity and says only what that part does for it. Each title begins with the
           chapter of its rule: Valid QSO, Running QSO, Who is called, What is sent, When it ends,
           Logging, Frequency and Special cases. */
    private import WstxMarks::*;

    requirement <'FR-041'> 'Valid QSO: when a QSO is a ValidQSO' {
        subject shack : WsjtRustShack::Shack;
        doc /* A QSO MUST count as a ValidQSO when both reports have been received and one side has
             confirmed with RR73, RRR or 73. */
        require WsjtRustQSORequirements::'CL-085-02' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-042'> 'Running QSO: when a QSO is a RunningQSO' {
        subject shack : WsjtRustShack::Shack;
        doc /* A QSO MUST count as a RunningQSO when OwnStation and OtherStation have sent each
             other a message and it is not yet a ValidQSO. */
        require WsjtRustQSORequirements::'CL-010-56' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'FR-043'> 'Running QSO: a RunningQSO is protected' {
        subject shack : WsjtRustShack::Shack;
        doc /* A RunningQSO MUST be protected: only the operator can interrupt it. */
        require WsjtRustAutoRequirements::'CL-039-36' { in :>> auto = shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = shack.stations.auto; }
        require WsjtRustQSORequirements::'CL-010-54' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-111-02' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'FR-044'> 'Who is called: the station the operator double-clicks' {
        subject shack : WsjtRustShack::Shack;
        doc /* A double-click MUST always select the OtherStation in Band Activity or Rx Frequency
             and take effect at once. */
        require WsjtRustStationRequirements::'CL-081-04' { in :>> station = shack.stations; }
        require WsjtRustManualSelectorRequirements::'CL-010-29' {
            in :>> manualSelector = shack.stations.manualSelector; }
        require WsjtRustAutoRequirements::'CL-039-37' { in :>> auto = shack.stations.auto; }
        require WsjtRustQSORequirements::'CL-010-01' { in :>> qso = shack.stations.qso; }
        require WsjtRustUIRequirements::'CL-037-05' {
            in :>> bandActivity = shack.stations.ui.bandActivity; }
        require WsjtRustUIRequirements::'CL-050-09' {
            in :>> rxFrequency = shack.stations.ui.rxFrequency; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-045'> 'Who is called: the top-ranked WaitingCaller' {
        subject shack : WsjtRustShack::Shack;
        doc /* When there is no RunningQSO, the station MUST answer the top-ranked WaitingCaller.
             With Auto off it does so only if "Answer callers" ('FR-063') allows it. */
        require WsjtRustQSORequirements::'CL-010-55' { in :>> qso = shack.stations.qso; }
        require WsjtRustRankingRequirements::'CL-039-40' {
            in :>> ranking = shack.stations.ranking; }
        require WsjtRustAutoRequirements::'CL-039-36' { in :>> auto = shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = shack.stations.auto; }
        require WsjtRustQSORequirements::'CL-010-54' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'FR-046'> 'Who is called: the top-ranked OtherStation' {
        subject shack : WsjtRustShack::Shack;
        doc /* When there is no QSO, Auto MUST call the top-ranked OtherStation in the classes 0
             to 2 ('FR-064'). */
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = shack.stations.auto; }
        require WsjtRustRankingRequirements::'CL-039-02' {
            in :>> ranking = shack.stations.ranking; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'FR-047'> 'Who is called: CQ when nobody is in the classes 0 to 2' {
        subject shack : WsjtRustShack::Shack;
        doc /* Otherwise, when 'FR-046' gives nobody to call, Auto MUST call CQ if "CQ when idle"
             (cqWhenIdle) is on and the band counts for the Contest. */
        require WsjtRustAutoRequirements::'CL-097-08' { in :>> auto = shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-11' { in :>> auto = shack.stations.auto; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'FR-048'> 'What is sent: the answer to the last message' {
        subject shack : WsjtRustShack::Shack;
        doc /* The OtherStation's last message MUST decide what the station sends:
             nothing to the station yet (CQ, or a message to someone else): call;
             call: report;
             report: R+report;
             R+report: RR73;
             RR73 or RRR, but the station has no report from it: report;
             RR73 or RRR: 73;
             73: nothing. */
        require WsjtRustQSORequirements::'CL-010-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-01' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-12' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-049'> 'What is sent: after an interruption' {
        subject shack : WsjtRustShack::Shack;
        doc /* After an interruption, what was already exchanged MUST still count. */
        require WsjtRustQSORequirements::'CL-010-34' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-050'> 'What is sent: the last message before the next station' {
        subject shack : WsjtRustShack::Shack;
        doc /* The station's last message MUST be sent before the station calls the next
             OtherStation. */
        require WsjtRustQSORequirements::'CL-011-04' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-051'> 'When it ends: a RunningQSO' {
        subject shack : WsjtRustShack::Shack;
        doc /* A RunningQSO MUST end when it is a ValidQSO, when nothing is left to send, or at the
             CallLimit. */
        require WsjtRustQSORequirements::'CL-011-04' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-45' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-052'> 'When it ends: the CallLimit' {
        subject shack : WsjtRustShack::Shack;
        doc /* The CallLimit MUST be set by "Leave" (leaveMode) and also apply before a RunningQSO.
             A call counts if the OtherStation could have answered but did not. */
        require WsjtRustQSORequirements::'CL-010-44' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-45' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-46' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-053'> 'When it ends: an OtherStation that works another' {
        subject shack : WsjtRustShack::Shack;
        doc /* "Leave when working another station" (leaveWhenWorkingAnother) MUST apply only
             before a RunningQSO. */
        require WsjtRustQSORequirements::'CL-010-45' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'FR-054'> 'When it ends: a CQ' {
        subject shack : WsjtRustShack::Shack;
        doc /* A CQ MUST end after "CQ calls without an answer" (cqCalls). */
        require WsjtRustQSORequirements::'CL-010-41' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-055'> 'When it ends: Halt QSO' {
        subject shack : WsjtRustShack::Shack;
        doc /* Halt QSO MUST end the QSO or the CQ. */
        require WsjtRustQSORequirements::'CL-011-04' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-056'> 'Logging: a ValidQSO logged' {
        subject shack : WsjtRustShack::Shack;
        doc /* A ValidQSO MUST be logged at once, and only once. */
        require WsjtRustQSORequirements::'CL-085-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustShackLogRequirements::'CL-010-04' { in :>> shackLog = shack.shackLog; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-057'> 'Logging: the same OtherStation in a row' {
        subject shack : WsjtRustShack::Shack;
        doc /* The same OtherStation MUST NOT be logged twice in a row on the same band and
             OperatingMode. */
        require WsjtRustShackLogRequirements::'CL-010-51' { in :>> shackLog = shack.shackLog; }
        require WsjtRustQSORequirements::'CL-085-02' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-058'> 'Frequency: the Rx offset' {
        subject shack : WsjtRustShack::Shack;
        doc /* The Rx offset MUST follow the OtherStation. */
        require WsjtRustQSORequirements::'CL-010-11' { in :>> qso = shack.stations.qso; }
        require WsjtRustReceiveRequirements::'CL-006-10' {
            in :>> receive = shack.stations.receive; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-059'> 'Frequency: the Tx offset' {
        subject shack : WsjtRustShack::Shack;
        doc /* The Tx offset MUST stay fixed unless there is a reason to move it:
             Before a RunningQSO, Auto moves it to a FreeSlot if it is not in one, or if the
             OtherStation does not answer. The "Move every" settings (moveEveryPSKHeard,
             moveEveryPSKNotHeard, moveEveryNoPSKSpots) say after how many calls, depending on what
             PSK Reporter shows.
             The operator can move it at any time, with Tx=Rx or Free, or by Shift-clicking in the
             waterfall. Tx=Rx stays for the entire QSO, or until the operator moves the Tx offset
             again. */
        require WsjtRustQSORequirements::'CL-010-11' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-35' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-53' { in :>> qso = shack.stations.qso; }
        require WsjtRustAutoRequirements::'CL-039-09' { in :>> auto = shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-05' { in :>> auto = shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-13' { in :>> auto = shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-35' { in :>> auto = shack.stations.auto; }
        require WsjtRustUIRequirements::'CL-037-04' {
            in :>> controls = shack.stations.ui.controls; }
        require WsjtRustUIRequirements::'CL-050-01' {
            in :>> waterfall = shack.stations.ui.waterfall; }
        require WsjtRustTransmitRequirements::'CL-009-03' {
            in :>> transmit = shack.stations.transmit; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'FR-060'> 'Special cases: the contest' {
        subject shack : WsjtRustShack::Shack;
        doc /* In a contest the QSO exchange MUST take the place of the report. */
        require WsjtRustQSORequirements::'CL-010-12' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-02' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-061'> 'Special cases: the Hound' {
        subject shack : WsjtRustShack::Shack;
        doc /* The Hound MUST have its own sequence and its own Tx offset. */
        require WsjtRustQSORequirements::'CL-024-04' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-111-10' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-062'> 'Special cases: the receiver stops' {
        subject shack : WsjtRustShack::Shack;
        doc /* If the receiver stops, the QSO MUST end. */
        require WsjtRustQSORequirements::'CL-010-41' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-011-04' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-063'> 'Special cases: the setting Answer callers' {
        subject shack : WsjtRustShack::Shack;
        doc /* "Answer callers" MUST be set to "After a CQ" (default) or "Always". */
        require WsjtRustQSORequirements::'CL-010-54' { in :>> qso = shack.stations.qso; }
        @BuildStatus { build = BuildProgress::planned; }
    }
}
