package WsjtRustStationRequirements {
    doc /* The rules of a station. */
    private import WstxMarks::*;

    requirement <'CL-024-06'> 'The activity in force' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST keep activityInForce as the contest selected for the shack or its
             own specialActivity gives it; its QSO and its receive are bound to it, so that
             receive decodes under it also without a QSO.
             The station owns specialActivity and the qsoExchange that goes with it: none at the
             first start, and at the shack's start what its StationRecord keeps ('CL-045-01').
             The controls read both and ask the station for another (SetSpecialActivity), which
             the station takes at once, also while a contest is selected, and updates its
             StationRecord, unless 'CL-039-35' refuses it.
             While a contest is selected for the shack (settingsPort.selectedContest, 'CL-063-10'),
             activityInForce is the contest's activity, and none for a contest without one;
             otherwise it is specialActivity. Under fieldDay and rtty the QSO exchange is always
             the station's qsoExchange, also under a contest. A contest selected or ended and a
             change of specialActivity change it at once, and it has no refusal of its own. When
             hound becomes activityInForce the Hound starts, and it ends when another activity
             takes its place ('CL-024-04'). hound while operatingMode is FT4 is none.
             The station never operates as WSJT-X's Fox, and never as its Q65 pileup, since Q65
             is no OperatingMode of the station: Activity has no such activity. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-081-01'> 'What switches Auto on and off' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST keep whether Auto is on (autoOn): on from the operator's SetAuto
             with on true, off from his SetAuto with on false and from an emergency halt, and off
             at its start; and leave the QSO as it is at his switch, on or off.
             autoOn is false at the station's start and is not saved. A SetAuto with on true
             (autoPort) makes it true, under every operating strategy and every contest, with no
             refusal and no confirmation; one that comes while it is true changes nothing. The
             station has its Auto only while autoOn is true (autoWhileOn).
             The causes of the off, each with its OffReason: offByOperator, a SetAuto with on
             false; offByEmergencyHalt, an emergency halt (EmergencyHalt via emergencyHaltPort,
             'CL-008-20'). offReason names the cause from the off until Auto is switched on again,
             and is absent before the first off.
             Nothing else switches Auto off: no operating strategy, no contest, no end of a QSO or
             of its sending, no refused transmission, no slice gone ('CL-005-09'), and nobody's
             absence.
             At a SetAuto with on false a QSO, a CQ and an answer to a repeat that waits
             ('CL-010-42') go on by the QSO's own rules. At an emergency halt the halt itself ends
             the QSO ('CL-008-20').
             Auto changes no setting, so the off gives none back. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-081-02'> 'The acts and the halts of a station given for the journal' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST give the shack (journalPort) each act 'CL-005-25' names that the
             operator or an agent gives its StationUI (uiPort), with what came of it, and each halt
             it gives its QSO and its transmit, with which halt it is.
             An Emergency halt asked in the StationUI is no ActDone: it reaches the shack by its
             own way (haltRequestPort).
             The reason of a refused ChooseBand is the bandRefusal the slice twin gives for it
             ('CL-008-11'). taken says that the owner was given the act: what became of a Tune then,
             'CL-111-12' says, and of a double-click Auto took, 'CL-039-38'. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-081-03'> 'What the station shows as worth a call is what Auto may call' {
        subject station : WsjtRustShack::OwnStation;
        doc /* Of the messages that do not go to the shack, the station MUST show as worth a call
             exactly those Auto may call by its own choice: those that have a rank.
             Every HighlightClass but toOwnCallsign and namesOwnCallsign applies to these messages
             alone, whether a CQ or an RRR, RR73 or 73 to another station. A CQ without a rank is
             grey with its reason, whatever the reason, and no other message is grey. */
        require WsjtRustRankingRequirements::'CL-055-02' { in :>> ranking = station.ranking; }
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = station.auto; }
        require WsjtRustUIRequirements::'CL-010-09' {
            in :>> bandActivity = station.ui.bandActivity; }
        require WsjtRustUIRequirements::'CL-050-09' {
            in :>> rxFrequency = station.ui.rxFrequency; }
        @DiffersFromSource {
            what = "WSJT-X colours every CQ; the station colours only one worth a call, so that "
                + "the operator sees whom he can still work ('CL-081-03').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-039-071'> 'Invented pictures of the band keep the two rules for a CQ' {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-081-03';
            verify WsjtRustRankingRequirements::'CL-039-39' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustAutoRequirements::'CL-039-05' { subject :>> auto = station.auto; }
        }
    }

    requirement <'CL-010-48'> 'The protocol of the selected mode followed' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST strictly follow the protocol of its OperatingMode.
             Its receive decodes each period by it, its QSO sends the messages of it in their order,
             and its transmit sends each in the station's own periods and in the form of it. */
        require WsjtRustReceiveRequirements::'CL-007-01' { in :>> receive = station.receive; }
        require WsjtRustQSORequirements::'CL-010-02' { in :>> qso = station.qso; }
        require WsjtRustTransmitRequirements::'CL-009-03' { in :>> transmit = station.transmit; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-042'> 'A repeat long after the QSO was logged' {
        subject station : WsjtRustShack::OwnStation;
        doc /* In FT8 with Auto off, more than 30 minutes after his QSO was logged, a station sends
               his R and signal report again: at the operator's double-click RRR goes to him once
               more, and the shack log keeps one record of his QSO. */
        @CaseLevel { level = 3; }
        objective {
            verify WsjtRustQSORequirements::'CL-010-42' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = station.qso; }
        }
    }

    requirement <'CL-063-03'> 'The operating strategy of a station' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST always have exactly one operating strategy of those the settings
             hold (selectedStrategy), and take the operator's choice of another
             (SetOperatingStrategy via strategySelectionPort).
             The strategies are those the settings hold (operatingStrategies): the built-in ones
             and the operator's own ('CL-216-01').
             At the shack's start the station takes up the one of exactly the name its
             StationRecord keeps ('CL-045-01') where the settings hold it, else Default
             (BuiltinOperatingStrategies::defaultName). A station whose slice is gone keeps its
             strategy ('CL-005-09').
             A SetOperatingStrategy is carried out when its name is exactly the name of a held
             strategy. Every other changes nothing, and so does one that 'CL-039-35' refuses. The
             station updates its StationRecord at each change of the strategy ('CL-045-01').
             The strategy is in force while no contest is selected for the shack ('CL-063-10'). A
             contest selected leaves it as it is, and when the contest ends it is in force again;
             one carried out meanwhile counts from then.
             A selected strategy is neither deleted nor renamed, also while a contest is selected
             ('CL-119-09'). Every other change of the held strategies leaves it selected; a changed
             key of it counts at once for the parts that are bound to selectedStrategy and read the
             keys from the settings ('CL-039-02', 'CL-010-41'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-008-07'> 'Band and OperatingMode selected' {
        subject station : WsjtRustShack::OwnStation;
        doc /* When the operator asks the station for another OperatingMode (SetOperatingMode via
             operatingModePort), the station MUST make it its operatingMode at once and update
             its StationRecord ('CL-045-01'), unless 'CL-119-09' refuses it.
             A SetOperatingMode that names the operatingMode the station has changes nothing. One
             taken or refused leaves transmitAllowed and emergencyHaltCause as they are (life). A
             change counts at once for receive, transmit and the QSO, which are bound to
             operatingMode: receive begins a new source. The slice twin reads operatingMode
             (slicePort) and keeps its slice at the desired dial frequency 'CL-008-11' gives for the
             new mode. The band the operator chooses, when the slice
             moves to it and the dial frequency are the slice twin's, which refuses a band by
             'CL-119-09' too and gives the station its band ('CL-008-11'), which the station keeps
             in its StationRecord ('CL-045-01').
             A selection is no emergency halt: nothing changes in another station, and what runs
             at another station refuses none ('CL-008-20'). */
        @DiffersFromSource {
            what = "WSJT-X keeps its QSO at a change of mode and ends only its repeated message "
                + "at a change of band (MainWindow::applyBandChange); the station refuses a band "
                + "or an OperatingMode while its QSO is active ('CL-119-09').";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-045-01'> 'The station\'s state kept and taken up' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST keep its state in its StationRecord at each change of a value the
             record keeps, and start with what the record keeps, as 'CL-045-04' says for the
             shack and its stations.
             The record keeps the station's band, its OperatingMode, the name of its operating
             strategy, its special activity and QSO exchange, its receive's rxOffset, its
             transmit's txOffset, its Tx power and its propagation mode (record, StationRecord);
             the contest selected is the settings' ('CL-063-10'). The settings keep the record
             under the station's letter (stationRecords). At each change of one of these values,
             whoever asked for it, the station sends its record as an UpdateEntry of the
             collection stationRecords with its letter as key (via settingsPort); an update of a
             letter without a record creates it.
             A value brought into its range at the start ('CL-006-10') is no change of it: the
             record is sent at the next change.
             At the shack's start the station takes up the record of its letter: its
             OperatingMode; the operating strategy of exactly the name kept where the settings hold
             one, else Default ('CL-063-03'); its special activity and QSO exchange; the Rx offset
             as its receive's rxOffset, as 'CL-006-10' says, and the Tx offset as its transmit's
             txOffset; the Tx power and the propagation mode each while its retain is on
             (retainTxPower, retainPropagationMode), as WSJT-X's Log QSO window, else absent.
             Its slice twin takes up its band ('CL-008-11'). Without a record of its letter the
             station starts with WSJT-X's values at its first start: ft8, Default, no special
             activity and no QSO exchange, Rx and Tx offsets of 1500 Hz, no Tx power and no
             propagation mode, and its slice twin with 20m.
             While the shack runs the station and its slice twin own these values, and the record
             is no copy. Nothing that would transmit by itself is kept ('CL-045-04'). Taking the
             record up keys nothing and ends no QSO, since none is in progress at the start. A
             station whose slice is gone and attached again keeps its
             values; it takes nothing up again. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: widgets/mainwindow_settings.cpp keeps "
                + "Mode, FT8 at first, and RxFreq and TxFreq, 1500 at first; Configuration.cpp "
                + "keeps the special operating activity and its exchanges; widgets/logqso.cpp "
                + "keeps TxPower and PropMode and restores each while SaveTxPower or SavePropMode "
                + "is on";
        }
        @BuildStatus { build = BuildProgress::built; }
    }
}
