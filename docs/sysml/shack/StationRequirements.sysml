package WsjtRustStationRequirements {
    doc /* The rules of a station and their test cases. */
    private import ScalarValues::Boolean;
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
             StationRecord, unless 'CL-119-09' refuses it.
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

    verification <'TC-024-015'> 'The activity in force kept' {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 1; }
        enum def ActivitySource {
            enum configActivity; enum houndNamed; enum contestActivity;
            enum contestWithoutActivity;
            enum exchangeChangedUnderContest {
                doc /* Under a contest with fieldDay a SetSpecialActivity brings another
                       qsoExchange: the station has it at once, and activityInForce stays. */
            }
        }
        enum def HoundMode { enum ft8; enum ft4 { doc /* its run: source houndNamed */ } }
        in source : ActivitySource default ActivitySource::configActivity {
            ref :> station.activityInForce; ref :> station.settingsPort.selectedContest;
            ref :> station.specialActivity; ref :> station.qsoExchange;
            ref :> station.strategySelectionPort.setSpecialActivity; }
        in houndMode : HoundMode default HoundMode::ft8 { ref :> station.operatingMode; }
        objective { verify 'CL-024-06'; }
    }

    requirement <'CL-081-01'> 'What switches Auto off, and what the QSO gets then' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST keep whether Auto is on (autoOn): on from the operator's SetAuto
             with on true, off from his SetAuto with on false and from an emergency halt, and off
             at its start; and at his switch off end the CQ and a QSO that is not started.
             autoOn is false at the station's start and is not saved. A SetAuto with on true
             (autoPort) makes it true, under every operating strategy and every contest, with no
             refusal and no confirmation; one that comes while it is true changes nothing. While
             autoOn is true the station has its Auto and no manual selector, otherwise its manual
             selector and no Auto (autoOrManual).
             The causes of the off, each with its OffReason: offByOperator, a SetAuto with on
             false; offByEmergencyHalt, an emergency halt (EmergencyHalt via emergencyHaltPort,
             'CL-008-20'). offReason names the cause from the off until Auto is switched on again,
             and is absent before the first off.
             Nothing else switches Auto off: no operating strategy, no contest, no end of a QSO or
             of its sending, no refused transmission, no slice gone ('CL-005-09'), and nobody's
             absence.
             At a SetAuto with on false the station gives HaltQSO to a QSO that calls CQ and to
             one that is not started (QSO::started). A started QSO runs on by the QSO's rules
             under the operator's hand, and the manual selector gives it up by its rule
             ('CL-010-41'). At an emergency halt the halt itself ends the QSO ('CL-008-20'). A
             HaltQSO lets a transmission on the air finish its period, and nothing is sent after
             it ('CL-011-04').
             Auto changes no setting, so the off gives none back: Hold Tx is the shack's setting,
             and holds as written from the off on ('CL-010-11'). */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-039-033'> 'Every cause of Auto off, with what the QSO gets' {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 1; }
        enum def OffCause { enum bySetAutoOff; enum byEmergencyHalt; }
        enum def OffHolding {
            enum notStartedQSO; enum noQSO;
            enum startedQSO {
                doc /* At the operator's off the station gives no HaltQSO: messageToSend stays. */
            }
        }
        enum def AutoSwitchOn { enum fromOff; enum whileOn; }
        in offCause : OffCause default OffCause::bySetAutoOff {
            ref :> station.autoPort.setAuto; ref :> station.emergencyHaltPort.haltGiven; }
        in holding : OffHolding default OffHolding::notStartedQSO {
            ref :> station.qso.started; ref :> station.qso.aPrioriContext; }
        in autoSwitchOn : AutoSwitchOn default AutoSwitchOn::fromOff {
            ref :> station.autoPort.setAuto; ref :> station.autoOn; }
        objective { verify 'CL-081-01'; }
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
             strategy. Every other changes nothing, and so does one that 'CL-119-09' refuses. The
             station updates its StationRecord at each change of the strategy ('CL-045-01').
             The strategy is in force while no contest is selected for the shack ('CL-063-10'). A
             contest selected leaves it as it is, and when the contest ends it is in force again;
             one carried out meanwhile counts from then.
             A selected strategy is neither deleted nor renamed, also while a contest is selected
             ('CL-119-09'). Every other change of the held strategies leaves it selected; a changed
             key of it counts at once for ranking, Auto and the manual selector, which are bound to
             selectedStrategy and read the keys from the settings ('CL-039-02', 'CL-039-22',
             'CL-010-41'). */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-039-032'> 'An operating strategy selected, not selected and in force again' {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 1; }
        enum def StrategyNamed { enum heldStrategy; enum selectedOne; enum unknownName; }
        enum def StrategyMoment {
            enum withoutContest;
            enum whileContestSelected {
                doc /* A strategy selected while a contest is selected for the shack, then the
                       contest ended: the contest's activity holds until then, and the strategy is
                       in force after it. */
            }
            enum settingsChangeOther;
        }
        in strategyNamed : StrategyNamed default StrategyNamed::heldStrategy {
            ref :> station.selectedStrategy;
            ref :> station.strategySelectionPort.setOperatingStrategy; }
        in strategyMoment : StrategyMoment default StrategyMoment::withoutContest {
            ref :> station.operatingStrategies; ref :> station.settingsPort.selectedContest;
            ref :> station.activityInForce; }
        in underAuto : Boolean default false { ref :> station.autoOn; }
        objective { verify 'CL-063-03'; }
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

    verification <'TC-009-005'> 'A selection of band or OperatingMode' {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 1; }
        enum def Selected { enum otherOperatingMode; enum sameOperatingMode; enum band; }
        enum def AtSelection {
            enum noQSO; enum callingCQ; enum qsoInProgress; enum onAir; enum tuneOn;
        }
        in selected : Selected default Selected::otherOperatingMode {
            ref :> station.operatingModePort.setOperatingMode; ref :> station.operatingMode;
            ref :> station.slicePort.qsoActive; ref :> station.band; }
        in atSelection : AtSelection default AtSelection::qsoInProgress {
            ref :> station.qso.aPrioriContext; ref :> station.transmit.onAir;
            ref :> station.transmit.tuneOn; ref :> station.transmitAllowed;
            ref :> station.emergencyHaltCause; }
        in autoOn : Boolean default false { ref :> station.autoOn; }
        objective { verify 'CL-008-07'; }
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

    verification <'TC-045-001'> 'The station\'s state kept at each change and taken up' {
        subject station : WsjtRustShack::OwnStation;
        @CaseLevel { level = 1; }
        enum def RecordOf { enum noRecord; enum ownLetter; enum otherLetterOnly; }
        enum def ChangedValue {
            enum noChange; enum band; enum operatingMode; enum operatingStrategy;
            enum specialActivity; enum rxOffset; enum txOffset; enum logFields;
        }
        enum def KeptStrategy {
            enum operatorsOwn {
                doc /* The record names a strategy of the operator's own that the settings hold. */
            }
            enum builtin { doc /* The record names a built-in other than Default. */ }
            enum notHeld {
                doc /* The record names none the settings hold: the station has Default. */
            }
        }
        in recordOf : RecordOf default RecordOf::ownLetter {
            ref :> station.settingsPort.stationRecords; ref :> station.letter;
            ref :> station.record; }
        in changed : ChangedValue default ChangedValue::noChange {
            ref :> station.settingsPort.updateEntry; ref :> station.band;
            ref :> station.operatingMode; ref :> station.selectedStrategy;
            ref :> station.specialActivity; ref :> station.receive.rxOffset;
            ref :> station.transmit.txOffset;
            ref :> station.txPower; ref :> station.propagationMode; }
        in keptStrategy : KeptStrategy default KeptStrategy::operatorsOwn {
            ref :> station.operatingStrategies; }
        in retainOn : Boolean default false {
            ref :> station.settingsPort.retainTxPower;
            ref :> station.settingsPort.retainPropagationMode; }
        in sliceAttachedAgain : Boolean default false {
            ref :> station.receive.sliceAudioPort.sliceLive; }
        objective { verify 'CL-045-01'; }
    }
}
