package WsjtRustNeeds {
    doc /* What the operator and the principal need of the whole shack. Each need stands on the
           shack, or on the shack's environment where it is about what the shack does with a
           thing outside, and requires the rules of the parts that keep it. */
    private import ScalarValues::*;
    private import WstxMarks::*;

    attribute def BehaviorBaseline {
        doc /* The release of WSJT-X the shack follows wherever it copies WSJT-X: the decoder, the
               protocol, the reports to PSK Reporter and every behaviour a mark names at it. */
        attribute suite : String = "WSJT-X";
        attribute release : String = "v3.3.0-beta4";
        attribute sourceCommit : String = "0f7d5928449ec747c3d1f6da1306f8c94404c3a9";
    }

    requirement <'FR-022'> 'Stations side by side on one PC' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST run a station for each slice its one radio offers, at most six,
             side by side in one program on one PC, each named by its letter, A to F, and each
             active while the slice of its letter is live.
             The stations share one transmitter, one callsign, one set of settings, one shack log
             and one shack time; each has its own slice, band, OperatingMode, QSO and StationUI.
             A radio over CAT offers one slice and so has one station, station A; a FLEX-6400 has
             two, a FLEX-6600 four. The slice count, a shack setting, says how many of them the
             radio controller opens; the radio gives each slice its letter, and the slice
             attaches to the station of that letter.
             No station is started or shut down by a slice that becomes live or is gone. A station
             without its slice keeps everything for the shack's run but its QSO in progress, which
             is halted and not logged, and its transmission and its Tune, which end at once; when
             the slice of its letter is live again it is active again. A station without its
             slice changes nothing in another station.
             The stations start by themselves at the program's start, and the radio is connected,
             and connected anew after a change of the radio settings, without an act of the
             operator ('CL-008-04'), but for his answer at a start without settings
             ('CL-005-24'). The shack ends when the operator confirms its closing in the ShackUI; at
             a change of its callsign it ends by itself and starts again ('FR-039', 'CL-005-09'). In
             both every station is shut down. No console window offers another end ('CL-005-23').
             When the program is started a second time on the same PC, the program started second
             shows the operator the main window of the first shack, or tells him why not, and ends
             (otherShack); the first shack goes on. Where the first shack has gone before that,
             the program started second goes on as an ordinary start ('CL-005-22'). */
        require WsjtRustShackRequirements::'CL-005-09' { in :>> shack = shack; }
        require WsjtRustShackRequirements::'CL-005-22' { in :>> shack = shack; }
        require WsjtRustShackRequirements::'CL-005-23' { in :>> shack = shack; }
        require WsjtRustRadioControllerRequirements::'CL-009-17' {
            in :>> transmitterTwin = shack.radioController.transmitterTwin; }
        @DiffersFromSource {
            what = "WSJT-X runs one station per program, each started with its own rig, settings "
                + "and log (main.cpp, --rig-name), and counts none; the shack is one program "
                + "with a station for each slice its one radio offers, at most six, named by "
                + "letter, sharing one set of settings, one shack log and one transmitter "
                + "('FR-022').";
        }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-000-003'> 'Up to six stations side by side' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 4; }
        enum def RadioSlices { enum oneSliceByCAT; enum twoSlices; enum fourSlices; }
        enum def StationEvent {
            enum none; enum sliceGone; enum attachedAgain; enum shackClosed;
            enum radioSettingsChanged {
                doc /* The radio settings change while nothing runs and the radio link is there:
                       every slice is gone, the radio is found and connected, and the stations are
                       active again. */
            }
        }
        in slices : RadioSlices default RadioSlices::twoSlices {
            ref :> shack.radioController.slicesOffered; ref :> shack.stations; }
        in sliceCountBelowOffered : Boolean default false {
            ref :> shack.settings.sliceCount; }
        in stationEvent : StationEvent default StationEvent::none {
            ref :> shack.radioController.sliceTwins.attached;
            ref :> shack.settings.settingsPort.saveShack;
            ref :> shack.shackLifePort.shackCloseAnswer; }
        in secondProgramStart : Boolean default false { ref :> shack.startRefusal; }
        objective { verify 'FR-022'; }
    }

    requirement <'FR-029'> 'The stations monitored' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST show the operator, in the ShackUI for what the stations share and in
             the StationUI of each station it concerns, every problem of what its stations need
             (the radio, the shack time, the decoding) that it cannot repair, as long as the
             problem lasts, and meanwhile transmit nothing while the radio is not as its twins
             keep it.
             What is shown, each by its owner, in the ShackUI: the radio found when it differs
             from the one the settings name (radioDiffers); why the radio cannot transmit, a
             missing radio link among it, and the wait to the next attempt (radioNotReady,
             retryAfterMs, 'CL-009-09'); the shack time's condition ('CL-043-01'); the
             LevelWarnings and the SWR fault ('CL-044-14'). In the StationUI: a slice that is not
             live (sliceLive); whether receive is ready and its receive level ('CL-006-02',
             'CL-006-09'); a period decoded too late ('CL-007-14'); why a transmission or a Tune
             did not start ('CL-111-01'); the cause of the last emergency halt
             (emergencyHaltCause, 'CL-008-20').
             A radio link that goes missing, also one that does not close, halts nothing by
             itself: the radio controller makes it anew by itself without end ('CL-008-04'), the
             transmitter twin refuses meanwhile, and the stations carry on by themselves when it
             is back. A fault at the radio that its twin
             cannot clear, and an SWR fault, are causes of the emergency halt of every station
             ('CL-008-20'); after it only a new start or a Tune transmits again. A fault lasts
             until a Tune check clears it or a change of the settings ends it as 'CL-009-09' says,
             an SWR fault until a Tune runs clean ('CL-044-21'). Receive goes on through all of
             it.
             While the shack time is not synchronized no transmission starts ('CL-009-02'); one
             under way runs to its end. */
        require WsjtRustShackRequirements::'CL-008-20' { in :>> shack = shack; }
        require WsjtRustUIRequirements::'CL-037-02' { in :>> controls = shack.stations.ui.controls; }
        require WsjtRustReceiveRequirements::'CL-006-02' { in :>> receive = shack.stations.receive; }
        require WsjtRustReceiveRequirements::'CL-006-09' { in :>> receive = shack.stations.receive; }
        require WsjtRustReceiveRequirements::'CL-007-14' { in :>> receive = shack.stations.receive; }
        require WsjtRustShackTimeRequirements::'CL-043-01' { in :>> shackTime = shack.shackTime; }
        require WsjtRustTransmitRequirements::'CL-111-01' { in :>> transmit = shack.stations.transmit; }
        require WsjtRustTransmitRequirements::'CL-009-02' { in :>> transmit = shack.stations.transmit; }
        require WsjtRustRadioControllerRequirements::'CL-008-04' {
            in :>> radioController = shack.radioController; }
        require WsjtRustRadioControllerRequirements::'CL-009-09' {
            in :>> transmitterTwin = shack.radioController.transmitterTwin; }
        require WsjtRustRadioControllerRequirements::'CL-044-14' {
            in :>> transmitterTwin = shack.radioController.transmitterTwin; }
        require WsjtRustRadioControllerRequirements::'CL-044-21' {
            in :>> transmitterTwin = shack.radioController.transmitterTwin; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-000-004'> 'A problem of what the stations need shown until it is gone' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        enum def Problem {
            enum sliceNotLive; enum radioDiffers; enum linkMissing; enum receiveNotReady;
            enum decodedLate; enum shackTimeNotSynchronized; enum levelWarning;
            enum faultAtRadio;
            enum linkDoesNotClose {
                doc /* The radio link goes missing and does not close: each station's QSO in
                       progress ends, no emergency halt comes, Auto stays as it was, and the radio
                       not ready shows until a new link is there. */
            }
        }
        enum def ProblemAt { enum receiving; enum transmitting; }
        in problem : Problem default Problem::linkMissing {
            ref :> shack.stations.ui.controls.sliceLive;
            ref :> shack.shackUI.radioControllerPort.radioDiffers;
            ref :> shack.shackUI.transmitterStatusPort.radioNotReady;
            ref :> shack.stations.ui.waterfall.receiveWaterfallPort.receiveReady;
            ref :> shack.shackUI.timeConditionPort.timeCondition;
            ref :> shack.shackUI.transmitterStatusPort.warnings;
            ref :> shack.stations.emergencyHaltCause; }
        in problemAt : ProblemAt default ProblemAt::receiving {
            ref :> shack.stations.transmitAllowed; }
        objective { verify 'FR-029'; }
    }

    requirement <'FR-030'> 'The radio connected' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* The shack MUST keep its one radio connected through the radio controller, over CAT
             or a FlexRadio's own API, while the shack is in service: keep every slice at the
             dial frequency and RadioMode its slice twin keeps and the transmitter as the
             transmitter twin keeps it, and set back whatever differs, whoever changed it, the
             dial too ('CL-044-10', 'CL-008-11'); make the radio link
             anew by itself after every loss, without end ('CL-008-04'); and meanwhile refuse the
             transmitter and show why (radioNotReady, 'CL-009-09'). It logs each exchange with a
             radio through CAT that fails ('CL-008-21').
             The radio controller is the only part connected to the radio (cat, receiveAudio,
             transmitAudio); a radio it cannot control is not used. How the radio is reached
             stands on those connections (CAT or the FlexRadioAPI, a SoundDevice or DAX); an
             error there that trying again cannot cure reaches the shack as a cause of the
             emergency halt (radioError, 'CL-008-20'). */
        require WsjtRustShackRequirements::'CL-008-20' { in :>> shack = environment.shack; }
        require WsjtRustRadioControllerRequirements::'CL-008-04' {
            in :>> radioController = environment.shack.radioController; }
        require WsjtRustRadioControllerRequirements::'CL-044-10' {
            in :>> radioController = environment.shack.radioController; }
        require WsjtRustRadioControllerRequirements::'CL-009-09' {
            in :>> transmitterTwin = environment.shack.radioController.transmitterTwin; }
        require WsjtRustRadioControllerRequirements::'CL-009-12' {
            in :>> transmitterTwin = environment.shack.radioController.transmitterTwin; }
        require WsjtRustRadioControllerRequirements::'CL-008-08' {
            in :>> link = environment.receiveAudio; }
        require WsjtRustRadioControllerRequirements::'CL-009-08' {
            in :>> link = environment.transmitAudio; }
        require WsjtRustRadioControllerRequirements::'CL-009-14' {
            in :>> link = environment.transmitAudio; }
        require WsjtRustRadioControllerRequirements::'CL-013-01' { in :>> link = environment.cat; }
        require WsjtRustRadioControllerRequirements::'CL-013-09' { in :>> link = environment.cat; }
        require WsjtRustRadioControllerRequirements::'CL-008-06' { in :>> link = environment.cat; }
        require WsjtRustRadioControllerRequirements::'CL-008-21' { in :>> link = environment.cat; }
        require WsjtRustRadioControllerRequirements::'CL-044-24' { in :>> link = environment.cat; }
        require WsjtRustUIRequirements::'CL-010-32' { in :>> shackUI = environment.shack.shackUI; }
        require WsjtRustSettingsRequirements::'CL-044-07' {
            in :>> settings = environment.shack.settings; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-000-005'> 'The radio connected, lost and connected again' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @CaseLevel { level = 3; }
        enum def RadioLink { enum cat; enum flexApi; }
        enum def LinkEvent { enum linkLost; enum linkBack; enum errorNotCured; }
        in radioLink : RadioLink default RadioLink::cat { ref :> environment.radio; }
        in linkEvent : LinkEvent default LinkEvent::linkLost {
            ref :> environment.shack.radioController.retryAfterMs;
            ref :> environment.shack.radioHaltPort.haltCauseSeen; }
        objective { verify 'FR-030'; }
    }

    requirement <'FR-019'> 'The shack presented to whoever works it' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* The shack MUST give the operator the ShackUI and a StationUI for each active
             station, in which he sees what each owner gives and from which each of his actions
             reaches its owner as a request ('CL-010-16'); and MUST let an agent work the shack
             and every station through the same UIs as the operator does, with the same requests
             to the same owners and the same refusals (operatorShack, operatorStations,
             agentShack, agentStations). Either the operator or one agent works the shack at a
             time (operatorOrAgent), which the shack does not check ('CL-012-02').
             The shack's own acts, the slice count, the shack's settings, the transmitter's
             values, the radio found and the slices, the emergency halt and the closing, are
             reached in the ShackUI (shackSettingsUI, transmitterStatus, radioControllerUI,
             haltRequest, shackLife); each station is worked in its StationUI, which the ShackUI
             places as a tab or as its own window, and from which the emergency halt is reached
             too (stationHaltRequest). The UIs reach the operator over the operator link, carried
             by HTTP to each BrowserPage, which is given every change of what it shows at once and
             polls nothing ('CL-003-08'), and the agent over the agent link ('CL-012-01'). */
        require WsjtRustUIRequirements::'CL-010-16' { in :>> ui = environment.shack.stations.ui; }
        require WsjtRustUIRequirements::'CL-010-16' { in :>> ui = environment.shack.shackUI; }
        require WsjtRustUIRequirements::'CL-010-30' { in :>> shackUI = environment.shack.shackUI; }
        require WsjtRustUIRequirements::'CL-017-01' { in :>> ui = environment.shack.stations.ui; }
        require WsjtRustUIRequirements::'CL-010-14' {
            in :>> controls = environment.shack.stations.ui.controls; }
        require WsjtRustUIRequirements::'CL-111-04' {
            in :>> controls = environment.shack.stations.ui.controls; }
        require WsjtRustUIRequirements::'CL-037-04' {
            in :>> controls = environment.shack.stations.ui.controls; }
        require WsjtRustUIRequirements::'CL-050-05' {
            in :>> controls = environment.shack.stations.ui.controls; }
        require WsjtRustUIRequirements::'CL-010-09' {
            in :>> bandActivity = environment.shack.stations.ui.bandActivity; }
        require WsjtRustUIRequirements::'CL-057-03' {
            in :>> bandActivity = environment.shack.stations.ui.bandActivity; }
        require WsjtRustUIRequirements::'CL-055-04' {
            in :>> bandActivity = environment.shack.stations.ui.bandActivity; }
        require WsjtRustUIRequirements::'CL-113-01' {
            in :>> bandActivity = environment.shack.stations.ui.bandActivity; }
        require WsjtRustUIRequirements::'CL-050-09' {
            in :>> rxFrequency = environment.shack.stations.ui.rxFrequency; }
        require WsjtRustUIRequirements::'CL-006-08' {
            in :>> waterfall = environment.shack.stations.ui.waterfall; }
        require WsjtRustQSORequirements::'CL-010-35' {
            in :>> qso = environment.shack.stations.qso; }
        require WsjtRustShackRequirements::'CL-003-08' { in :>> link = environment.operatorShack; }
        require WsjtRustShackRequirements::'CL-003-08' { in :>> link = environment.operatorStations; }
        require WsjtRustShackRequirements::'CL-003-10' { in :>> link = environment.operatorShack; }
        require WsjtRustShackRequirements::'CL-003-10' { in :>> link = environment.operatorStations; }
        require WsjtRustShackRequirements::'CL-012-01' { in :>> link = environment.agentShack; }
        require WsjtRustShackRequirements::'CL-012-01' { in :>> link = environment.agentStations; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-002'> 'The shack presented to the operator and to an agent' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @CaseLevel { level = 3; }
        enum def WorkedBy { enum byOperator; enum byAgent; }
        enum def WorkedIn { enum shackUI; enum stationUI; }
        in workedBy : WorkedBy default WorkedBy::byOperator {
            ref :> environment.operator; ref :> environment.agent; }
        in workedIn : WorkedIn default WorkedIn::stationUI {
            ref :> environment.shack.shackUI; ref :> environment.shack.stations.ui; }
        objective { verify 'FR-019'; }
    }

    requirement <'FR-028'> 'QSOs worked' {
        subject shack : WsjtRustShack::Shack;
        doc /* When a station's QSO takes a QSO start, from the manual selector or from Auto, the
             shack MUST carry the QSO on message by message, by itself, until it is completed and
             in the shack log, or halted. When it is completed, an exact entry of the wanted list
             with the other station's callsign, added before the second in which the QSO ends,
             is off the list, and a pattern stays on it. The one exception is a write error of the
             shack log: the QSO is then not logged, an exact entry stays on the list, and the
             ShackUI shows it ('CL-010-04').
             Ranking filters and orders the stations by the contest selected, else by the
             station's operating strategy, and ranks a station that calls the shack at the top
             ('CL-039-02').
             While Auto is on, the station in the top line of Band Activity is called by itself
             ('CL-039-05', 'CL-097-08'). While Auto is off, a station is called or answered only
             at the operator's click, whichever line it stands in, also one without a rank
             ('CL-010-29').
             The contest or the operating strategy says when a station is given up and after how
             many CQs a CQ ends, with Auto on ('CL-097-04', 'CL-097-08') and off ('CL-010-41')
             alike.
             A start reaches the QSO the same way whoever chose it ('CL-111-02'); the QSO goes on
             by its reply rule ('CL-010-02') and ends only as 'CL-011-04' says; at its completion
             it hands the shack log its CompletedQSO once ('CL-085-02'), which the shack log
             always takes ('CL-010-04'). When the other station of a logged QSO shows that he did
             not copy the shack's last message, a start sends it again, and the QSO is not logged
             twice ('CL-010-42'). Ranking reports the worked exact entry ('CL-124-03'),
             and the settings take it off the list ('CL-039-01'). */
        require WsjtRustQSORequirements::'CL-111-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-011-04' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-085-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-42' { in :>> qso = shack.stations.qso; }
        require WsjtRustShackLogRequirements::'CL-010-04' { in :>> shackLog = shack.shackLog; }
        require WsjtRustManualSelectorRequirements::'CL-010-29' {
            in :>> manualSelector = shack.stations.manualSelector; }
        require WsjtRustManualSelectorRequirements::'CL-010-41' {
            in :>> manualSelector = shack.stations.manualSelector; }
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-04' { in :>> auto = shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-08' { in :>> auto = shack.stations.auto; }
        require WsjtRustRankingRequirements::'CL-039-02' {
            in :>> ranking = shack.stations.ranking; }
        require WsjtRustReceiveRequirements::'CL-003-11' { in :>> receive = shack.stations.receive; }
        require WsjtRustReceiveRequirements::'CL-007-16' { in :>> receive = shack.stations.receive; }
        require WsjtRustRadioControllerRequirements::'CL-008-02' {
            in :>> sliceTwin = shack.radioController.sliceTwins; }
        require WsjtRustRadioControllerRequirements::'CL-009-06' {
            in :>> transmitterTwin = shack.radioController.transmitterTwin; }
        require WsjtRustBandPictureRequirements::'CL-008-03' {
            in :>> bandPicture = shack.stations.bandPicture; }
        require WsjtRustShackLogRequirements::'CL-085-03' { in :>> shackLog = shack.shackLog; }
        require WsjtRustReceiveRequirements::'CL-003-15' { in :>> receive = shack.stations.receive; }
        require WsjtRustReceiveRequirements::'CL-007-06' { in :>> receive = shack.stations.receive; }
        require WsjtRustReceiveRequirements::'CL-007-07' { in :>> receive = shack.stations.receive; }
        require WsjtRustReceiveRequirements::'CL-007-08' { in :>> receive = shack.stations.receive; }
        require WsjtRustReceiveRequirements::'CL-007-04' { in :>> receive = shack.stations.receive; }
        require WsjtRustReceiveRequirements::'CL-057-02' { in :>> receive = shack.stations.receive; }
        require WsjtRustRadioControllerRequirements::'CL-008-19' {
            in :>> sliceTwin = shack.radioController.sliceTwins; }
        require WsjtRustRankingRequirements::'CL-124-03' { in :>> ranking = shack.stations.ranking; }
        require WsjtRustSettingsRequirements::'CL-039-01' { in :>> settings = shack.settings; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-000-001'> 'A QSO carried on and logged' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def StartedBy { enum byManualSelector; enum byAuto; }
        enum def QSOEnd { enum completed; enum halted; }
        enum def WantedEntryKind {
            enum noEntry;
            enum exactEntry { doc /* The other station's exact callsign, added before the second
                in which the QSO ends. */ }
            enum patternEntry { doc /* A pattern that matches the other station's callsign, added
                before the second in which the QSO ends. */ }
        }
        in startedBy : StartedBy default StartedBy::byManualSelector {
            ref :> shack.stations.manualSelector.startPort;
            ref :> shack.stations.auto.startPort; }
        in qsoEnd : QSOEnd default QSOEnd::completed {
            ref :> shack.shackLog.completedQSOPort; ref :> shack.stations.ui.controls.haltQSOPort; }
        in wantedEntry : WantedEntryKind default WantedEntryKind::noEntry {
            ref :> shack.settings.wantedList; }
        in operatingMode : WsjtRustSettings::OperatingMode default WsjtRustSettings::OperatingMode::ft8 {
            ref :> shack.stations.operatingModePort.setOperatingMode; }
        objective { verify 'FR-028'; }
    }

    requirement <'FR-032'> 'Auto works the station' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* When the operator switches Auto on at a station, under any operating strategy or
             contest, the shack MUST have that station work one QSO after another by itself,
             calling as 'FR-028' says or calling CQ, until the operator switches Auto off or an
             emergency halt does.
             Auto gives each start with a station only after the QSO before has ended
             ('CL-039-05', 'CL-097-08', 'CL-097-11'); it leaves a station by HaltQSO
             ('CL-097-04', 'CL-097-06'); it chooses the Tx offset among the free slots
             ('CL-039-09', 'CL-097-05', 'CL-097-13'); it waits when it cannot work the contest
             ('CL-098-08'). What it does when switched on and what switches it off are
             'CL-039-22' and 'CL-081-01'; whom to call is ranking's ('CL-039-02'), with who hears
             the station from the spots the band picture takes from PSK Reporter ('CL-039-20')
             over the pskSpots connection ('CL-039-27'). */
        require WsjtRustShackRequirements::'CL-008-20' { in :>> shack = environment.shack; }
        require WsjtRustStationRequirements::'CL-081-01' {
            in :>> station = environment.shack.stations; }
        require WsjtRustRankingRequirements::'CL-039-02' {
            in :>> ranking = environment.shack.stations.ranking; }
        require WsjtRustAutoRequirements::'CL-039-22' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-08' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-11' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-04' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-06' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-09' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-05' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-13' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-098-08' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-34' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustReceiveRequirements::'CL-065-01' {
            in :>> receive = environment.shack.stations.receive; }
        require WsjtRustBandPictureRequirements::'CL-039-20' {
            in :>> bandPicture = environment.shack.stations.bandPicture; }
        require WsjtRustBandPictureRequirements::'CL-039-27' { in :>> link = environment.pskSpots; }
        require WsjtRustUIRequirements::'CL-039-31' {
            in :>> controls = environment.shack.stations.ui.controls; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-000-007'> 'Auto works stations one after another' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @CaseLevel { level = 3; }
        enum def AutoCourse { enum callRanked; enum callCQ; }
        enum def SelectedKind { enum aStrategy; enum aContest; }
        in course : AutoCourse default AutoCourse::callRanked {
            ref :> environment.shack.stations.auto.startPort; }
        in selectedKind : SelectedKind default SelectedKind::aStrategy {
            ref :> environment.shack.stations.selectedStrategy;
            ref :> environment.shack.settings.selectedContest; }
        objective { verify 'FR-032'; }
    }

    requirement <'FR-033'> 'A setting or a selection taking effect' {
        subject shack : WsjtRustShack::Shack;
        doc /* When the operator changes a setting or selects a contest, or selects for a station a
             band, an OperatingMode, an operating strategy or a special activity, or the settings
             take a newer CountryFile or MostWantedList ('CL-055-06', 'CL-039-30'), every part
             MUST work with the change from then on: at every station for a setting or a contest,
             at that station for a station's selection.
             It holds because each value has one owner, which every reader reads and of which no
             reader keeps a copy: the settings own every setting and the contest selected for the
             shack and keep them from one run to the next ('CL-005-07', 'CL-063-10'); the station
             owns its OperatingMode, its operating strategy and its special activity
             ('CL-008-07', 'CL-063-03', 'CL-024-06'); the slice twin owns the station's band
             ('CL-008-11'). The operator asks each owner, for the shack in the ShackUI
             (shackSettingsUI) and for a station in its StationUI (modeChoice, bandChoice,
             strategySelection, the station's own Tx power and propagation mode among them); a
             StationUI changes nothing of the shack but the contest, an entry of the wanted list
             ('CL-005-07') and the waterfall's adjustments, Zero, Gain, Speed and its height,
             which change the shack's display settings for every StationUI (settingsUI).
             A change that would hurt what runs is refused and takes no effect ('CL-119-09'). At
             a change of the radio settings ('CL-005-02') the radio controller connects anew by
             itself ('CL-008-04'). An edited working frequency moves no dial until the next
             choice of a band, change of the OperatingMode or change of the radio settings
             ('CL-008-11', 'CL-005-15'). A change of the settings directory takes effect at the
             next start of the program. A change of the shack's callsign starts the shack again, and
             it works from the new start on with the callsign the settings then hold ('FR-039'). At
             a start without settings the operator says first whether new ones are written or which
             directory holds his, and until then no setting is kept, the settingsDirectory excepted
             ('CL-005-24', 'CL-010-40').
             The shack and each station keep their state at every change and take it up at the
             next start of the program ('CL-045-04'): the settings with the contest selected, and
             a station with the band, OperatingMode, special activity and offsets its StationRecord
             keeps and the operating strategy it names ('CL-045-01'), and its slice twin gives the
             radio the dial of that band and OperatingMode ('CL-005-15'). A station's selections
             hold also while its slice is gone. */
        require WsjtRustSettingsRequirements::'CL-005-07' { in :>> settings = shack.settings; }
        require WsjtRustSettingsRequirements::'CL-055-06' { in :>> settings = shack.settings; }
        require WsjtRustSettingsRequirements::'CL-039-30' { in :>> settings = shack.settings; }
        require WsjtRustStationRequirements::'CL-008-07' { in :>> station = shack.stations; }
        require WsjtRustStationRequirements::'CL-063-03' { in :>> station = shack.stations; }
        require WsjtRustStationRequirements::'CL-024-06' { in :>> station = shack.stations; }
        require WsjtRustStationRequirements::'CL-045-01' { in :>> station = shack.stations; }
        require WsjtRustRadioControllerRequirements::'CL-008-11' {
            in :>> sliceTwin = shack.radioController.sliceTwins; }
        require WsjtRustRadioControllerRequirements::'CL-005-15' {
            in :>> sliceTwin = shack.radioController.sliceTwins; }
        require WsjtRustShackRequirements::'CL-045-04' { in :>> shack = shack; }
        require WsjtRustShackRequirements::'CL-119-09' { in :>> shack = shack; }
        require WsjtRustShackRequirements::'CL-005-19' { in :>> shack = shack; }
        require WsjtRustShackRequirements::'CL-005-20' { in :>> shack = shack; }
        require WsjtRustSettingsRequirements::'CL-005-01' { in :>> settings = shack.settings; }
        require WsjtRustSettingsRequirements::'CL-005-21' { in :>> settings = shack.settings; }
        require WsjtRustSettingsRequirements::'CL-005-24' { in :>> settings = shack.settings; }
        require WsjtRustSettingsRequirements::'CL-098-02' { in :>> settings = shack.settings; }
        require WsjtRustSettingsRequirements::'CL-063-10' { in :>> settings = shack.settings; }
        require WsjtRustUIRequirements::'CL-111-09' { in :>> controls = shack.stations.ui.controls; }
        require WsjtRustUIRequirements::'CL-227-02' { in :>> controls = shack.stations.ui.controls; }
        require WsjtRustUIRequirements::'CL-227-01' { in :>> shackUI = shack.shackUI; }
        require WsjtRustUIRequirements::'CL-010-40' { in :>> shackUI = shack.shackUI; }
        require WsjtRustUIRequirements::'CL-039-04' { in :>> ui = shack.stations.ui; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-008'> 'A setting or a selection taking effect at a station' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        enum def Change {
            enum bandOrOperatingMode; enum setting; enum operatingStrategy;
            enum contest {
                doc /* A contest selected in one station's controls is in force at every
                       station. */
            }
            enum wantedCallsign {
                doc /* A callsign put on the wanted list in one station's StationUI is wanted at
                       every station. */
            }
            enum specialActivity; enum fileTaken; enum radioSetting; enum nextStart;
            enum highlightsEdited {
                doc /* The highlights of an operating strategy edited in the ShackUI: at the
                       station that has it selected the rows of the latest period get the new
                       highlight in Band Activity and Rx Frequency. */
            }
            enum createdAtStart {
                doc /* The program starts with an empty directory: the page shows the question, and
                       nothing has reached the radio. After the CreateSettings the file is there,
                       the shack is in service and the radio is searched; the next start asks
                       nothing. */
            }
        }
        in change : Change default Change::bandOrOperatingMode {
            ref :> shack.stations.operatingModePort.setOperatingMode;
            ref :> shack.radioController.sliceTwins.bandChoicePort.chooseBand;
            ref :> shack.settings.settingsPort.saveShack;
            ref :> shack.settings.stationRecords;
            ref :> shack.stations.strategySelectionPort.setOperatingStrategy;
            ref :> shack.settings.settingsPort.selectContest;
            ref :> shack.settings.settingsPort.createEntry; ref :> shack.settings.wantedList;
            ref :> shack.stations.strategySelectionPort.setSpecialActivity;
            ref :> shack.settings.settingsPort.updateCountryFile;
            ref :> shack.settings.radio; ref :> shack.settings.settingsPort.updateEntry;
            ref :> shack.stations.ranking.rankingPort.rankedMessage;
            ref :> shack.settings.settingsPort.createSettings;
            ref :> shack.settings.settingsQuestion; ref :> shack.shackInService; }
        in refused : Boolean default false {
            ref :> shack.stations.autoOn; }
        assert constraint nothingRunsAtACreatedStart {
            change != Change::createdAtStart or not refused }
        objective { verify 'FR-033'; }
    }

    verification <'TC-000-012'> 'A setting taking effect at every station' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 4; }
        objective { verify 'FR-033'; }
    }

    requirement <'FR-034'> 'The shack log updated from a file' {
        subject shack : WsjtRustShack::Shack;
        doc /* When the operator gives the shack another log program's ADIF file in the ShackUI
             (logFiles), the shack MUST take every QSO of it into the shack log once, with each
             field of the file that ShackLogRecord names, checked against the QSOs the shack log
             holds, so that the ranking of every station counts them as WorkedBefore, and tell him
             which values it corrected or left out; a file of which it cannot take every QSO it
             refuses whole, but for the callsign logs written before a write error ('CL-010-18').
             The shack log merges no other log: a foreign log comes in only by this log import
             ('CL-010-18'). The file reaches the shack in parts over the operator link or the
             agent link ('CL-003-13', 'CL-012-02'). Each QSO goes into the log of the callsign it
             names, so it counts as WorkedBefore while that callsign is the shack's ('FR-039'). */
        require WsjtRustShackLogRequirements::'CL-010-18' { in :>> shackLog = shack.shackLog; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-009'> 'An ADIF file taken into the shack log' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        in qsoHeldAlready : Boolean default false {
            ref :> shack.shackLog.logFilePort.logImport; ref :> shack.shackLog.records; }
        objective { verify 'FR-034'; }
    }

    requirement <'FR-035'> 'The shack log given out' {
        subject shack : WsjtRustShack::Shack;
        doc /* When the operator asks in the ShackUI (logFiles), the shack MUST
             give him the log of the shack's callsign as an ADIF file of every record
             ('CL-010-23'), or the QSOs of a contest since its latest selection in that log as a
             CabrilloFile ('CL-010-21'). Either reads only that log's records and kept selections
             and the settings, and changes nothing. */
        require WsjtRustShackLogRequirements::'CL-010-23' { in :>> shackLog = shack.shackLog; }
        require WsjtRustShackLogRequirements::'CL-010-39' { in :>> shackLog = shack.shackLog; }
        require WsjtRustShackLogRequirements::'CL-010-21' { in :>> shackLog = shack.shackLog; }
        require WsjtRustShackRequirements::'CL-005-20' { in :>> shack = shack; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-010'> 'The shack log given out as a file' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        enum def ExportForm { enum adif; enum cabrillo; }
        in form : ExportForm default ExportForm::adif {
            ref :> shack.shackLog.logFilePort.exportLog;
            ref :> shack.shackLog.logFilePort.exportCabrillo; }
        objective { verify 'FR-035'; }
    }

    requirement <'FR-036'> 'The stations given to the external logs' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* The shack MUST give each external log, for each station as one instance of the
             WSJT-X UDP protocol, the station's status, its decoded messages and each QSO it
             logs, as WSJT-X gives them to its UDP server.
             The externalLogMessages connection keeps a link to every enabled UDPTarget of the
             settings and sends each the messages it selects ('CL-040-01'): the Status of each
             station ('CL-040-07'), each decoded message once as Decode ('CL-040-04'), Clear at
             each change of a station's band ('CL-040-10'), and each QSO the shack log keeps as
             QSO Logged and Logged ADIF ('CL-112-05'). The shack takes no command from an
             external log. */
        require WsjtRustShackLogRequirements::'CL-040-01' {
            in :>> link = environment.externalLogMessages; }
        require WsjtRustShackLogRequirements::'CL-040-07' {
            in :>> link = environment.externalLogMessages; }
        require WsjtRustShackLogRequirements::'CL-040-04' {
            in :>> shackLog = environment.shack.shackLog; }
        require WsjtRustShackLogRequirements::'CL-040-10' {
            in :>> shackLog = environment.shack.shackLog; }
        require WsjtRustShackLogRequirements::'CL-112-05' {
            in :>> shackLog = environment.shack.shackLog; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-011'> 'Each station given to an external log' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @CaseLevel { level = 3; }
        enum def GivenMessage {
            enum status; enum decodedMessage; enum bandChanged; enum qsoLogged;
        }
        enum def StationsRunning { enum oneStation; enum severalStations; }
        in given : GivenMessage default GivenMessage::qsoLogged {
            ref :> environment.shack.shackLog.externalLogPort.stationStatus;
            ref :> environment.shack.shackLog.externalLogPort.stationDecode;
            ref :> environment.shack.shackLog.externalLogPort.decodesCleared;
            ref :> environment.shack.shackLog.externalLogPort.completedQSO; }
        in stations : StationsRunning default StationsRunning::oneStation {
            ref :> environment.shack.stations; }
        in externalLogListens : Boolean default true {
            ref :> environment.externalLog; ref :> environment.externalLogMessages; }
        objective { verify 'FR-036'; }
    }

    requirement <'FR-037'> 'The logged QSOs uploaded to LoTW' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* The shack MUST upload each logged QSO to LoTW, through TQSL on the shack's PC, so
             that LoTW can confirm it.
             At the shack's end the shack log uploads every record not yet sent, in parts, and
             marks the records of a part sent only when LoTW took that part; a record left not yet
             sent goes with the next end of the shack, and the ShackUI shows why an upload failed. A
             QSO TQSL cannot sign stays not yet sent, holds no other back and is shown to the
             operator, from the next start of the shack on, until it is sent ('CL-010-33'). The log
             of each callsign goes by itself, signed for that callsign; while the operator has named
             no station location for it, its QSOs wait, and the ShackUI shows them. */
        require WsjtRustShackLogRequirements::'CL-010-33' {
            in :>> shackLog = environment.shack.shackLog; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-013'> 'The logged QSOs uploaded to LoTW at the shack\'s end' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @CaseLevel { level = 3; }
        enum def UploadEnd {
            enum taken; enum failed; enum noStationLocation;
            enum twoLogs {
                doc /* QSOs logged under two callsigns, each with its station location: TQSL takes
                       two uploads, each of the QSOs of one callsign and signed for it. */
            }
        }
        enum def QSOsToSend {
            enum newToTQSL { doc /* TQSL signs each and has signed none before. */ }
            enum signedBefore {
                doc /* TQSL has signed the QSO before and LoTW never received it: it is sent and
                       marked sent. */
            }
            enum notSigned {
                doc /* TQSL cannot sign one of the QSOs: the others are sent, and the next start of
                       the shack gives it as not signed; once TQSL signs it, it is sent and given
                       no more. */
            }
            enum largeLog {
                doc /* More QSOs than one end of the shack can send, and a new one logged before the
                       next end: the first end stops at the time limit and leaves a
                       lotwUploadFailure (timeLimit); the new one goes first at the next; after
                       further ends all are sent, and the end that sends the last part removes the
                       lotwUploadFailure. */
            }
        }
        in uploadEnd : UploadEnd default UploadEnd::taken {
            ref :> environment.lotwUpload;
            ref :> environment.shack.shackLog.settingsPort.lotwStationLocations;
            ref :> environment.shack.shackLog.callsignLogs;
            ref :> environment.shack.shackLog.lotwUploadFailures; }
        in qsosToSend : QSOsToSend default QSOsToSend::newToTQSL {
            ref :> environment.lotwUpload; ref :> environment.shack.shackLog.records;
            ref :> environment.shack.shackLog.logFilePort.lotwNotSigned;
            ref :> environment.shack.shackLog.logFilePort.lotwNotSignedQSOs; }
        in leftFromBefore : Boolean default false { ref :> environment.shack.shackLog.records; }
        objective { verify 'FR-037'; }
    }

    requirement <'FR-038'> 'The decoded stations reported to PSK Reporter' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* While the operator allows it (receptionReportsSent), the shack MUST report to PSK
             Reporter the other stations its stations decode, as WSJT-X does, each station's band
             picture its own, and send over the receptionReports connection nothing beyond what a
             reception report gives ('CL-039-28'). */
        require WsjtRustBandPictureRequirements::'CL-039-28' {
            in :>> bandPicture = environment.shack.stations.bandPicture; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-014'> 'The decoded stations reported while the operator allows it' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @CaseLevel { level = 3; }
        enum def ReportsAllowed {
            enum allowed; enum notAllowed; enum switchedOn; enum switchedOff;
        }
        enum def StationsRunning { enum oneStation; enum severalStations; }
        in allowed : ReportsAllowed default ReportsAllowed::allowed {
            ref :> environment.shack.settings.receptionReportsSent;
            ref :> environment.receptionReports; }
        in stations : StationsRunning default StationsRunning::oneStation {
            ref :> environment.shack.stations.bandPicture; }
        objective { verify 'FR-038'; }
    }

    requirement <'FR-039'> 'The shack\'s callsign changed' {
        subject shack : WsjtRustShack::Shack;
        doc /* When the operator changes the shack's callsign, the shack MUST start again and work
             with the log of that callsign alone, so that a station worked under one callsign only
             is WorkedBefore under that one alone, and lose no QSO of any callsign.
             The settings hold the callsign ('CL-005-07'); once they have kept another one the
             shack ends in its order and starts again ('CL-005-09'). Where the operator has named
             another settings directory in that run, the new start takes the settings of that
             directory, its callsign among them ('CL-005-02'). The shack log keeps a log for each
             callsign and gives that of the one it starts with ('CL-010-37'), and ranking judges by
             its records ('CL-010-13'). A log file that serves every callsign is taken apart into
             those logs at the shack's start ('CL-010-38'). */
        require WsjtRustShackRequirements::'CL-005-09' { in :>> shack = shack; }
        require WsjtRustShackLogRequirements::'CL-010-37' { in :>> shackLog = shack.shackLog; }
        require WsjtRustShackLogRequirements::'CL-010-38' { in :>> shackLog = shack.shackLog; }
        require WsjtRustRankingRequirements::'CL-010-13' {
            in :>> ranking = shack.stations.ranking;
        }
        require WsjtRustSettingsRequirements::'CL-005-07' { in :>> settings = shack.settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-015'> 'A station worked under one callsign of the shack' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        enum def CallsignNow {
            doc /* The shack's callsign when the station worked under the first is decoded again. */
            enum changed {
                doc /* A callsign without a log file: after the restart its file is there, the
                       station is not WorkedBefore, and nothing transmits. */
            }
            enum changedBack {
                doc /* The first callsign again: after the second restart the station is
                       WorkedBefore. */
            }
        }
        in callsignNow : CallsignNow default CallsignNow::changed {
            ref :> shack.settings.settingsPort.saveShack; ref :> shack.shackLog.callsignLogs;
            ref :> shack.life; ref :> shack.stations.transmit.onAir;
            ref :> shack.stations.ranking.workedBeforePort.records; }
        objective { verify 'FR-039'; }
    }
}
