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

    verification <'TC-000-017'>
    'An SWR fault and a PC clock far off shown, and nothing sent meanwhile'
    {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def Course {
            doc /* What is wrong at the radio or at the PC clock, and what the page shows and the
                   station does until it is gone. In FT4. */
            enum swrFault {
                doc /* An SWR fault comes while the station transmits with Auto on: the transmitter
                       and Auto go off, and nothing is sent until a Tune runs clean. */
            }
            enum pcClockOff {
                doc /* The PC clock is so far off that no station is decoded ('CL-043-04'). Once the
                       page shows that the shack time is not synchronized ('CL-043-01'), the band is
                       quiet and the operator starts his CQ: an own period passes, and nothing is
                       transmitted ('CL-009-02'). Then stations are heard again, the shack time is
                       synchronized, and the CQ goes out. */
            }
        }
        in course : Course default Course::swrFault {
            ref :> shack.shackUI.transmitterStatusPort.warnings;
            ref :> shack.stations.emergencyHaltCause; ref :> shack.stations.autoOn;
            ref :> shack.stations.transmit.tunePort.setTune; ref :> shack.stations.transmit.onAir;
            ref :> shack.shackTime.pcTimePort;
            ref :> shack.shackUI.timeConditionPort.timeCondition;
            ref :> shack.stations.ui.controls.manualCQPort.startCQ; }
        objective {
            verify 'FR-029';
            verify WsjtRustTransmitRequirements::'CL-009-02' {
                subject :>> transmit = shack.stations.transmit; }
            verify WsjtRustShackTimeRequirements::'CL-043-01' {
                subject :>> shackTime = shack.shackTime; }
            verify WsjtRustReceiveRequirements::'CL-043-04' {
                subject :>> receive = shack.stations.receive; }
        }
    }

    verification <'TC-000-021'> 'The audio drive brought in order during a transmission' {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        objective {
            verify WsjtRustRadioControllerRequirements::'CL-044-12' {
                subject :>> transmitterTwin = shack.radioController.transmitterTwin; }
            verify WsjtRustRadioControllerRequirements::'CL-044-14' {
                subject :>> transmitterTwin = shack.radioController.transmitterTwin; }
        }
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
        @ForRegressionTests;
        enum def Course {
            doc /* What the radio loses while the station transmits, and what the station does until
                   it is back. In FT4. */
            enum audioThenCatLost {
                doc /* During a transmission the audio of the radio goes in both directions, then in
                       a later one its CAT link. Each time the shack's tone ends at once, the
                       release goes out where the link still carries it, the page says why, and the
                       station is back by itself with its dial frequency. While the CAT link is gone
                       the dial is changed at the radio: on the next link the station's dial
                       frequency is set at the radio again without an act of the operator
                       ('CL-044-10'). After the loss of the CAT link the radio link log in the
                       folder Logs of the dataDirectory has the lines of the exchanges with the
                       radio that failed ('CL-008-21'). Where the release is confirmed, no emergency
                       halt comes. Where it is not, it is one (radioError), a radio still keyed is
                       released on the next link, and nothing is sent until a Tune check has cleared
                       the fault. */
            }
        }
        in course : Course default Course::audioThenCatLost {
            ref :> environment.cat; ref :> environment.transmitAudio;
            ref :> environment.receiveAudio; ref :> environment.cat.radioLinkLog;
            ref :> environment.shack.shackUI.transmitterStatusPort.radioNotReady;
            ref :> environment.shack.radioController.retryAfterMs;
            ref :> environment.shack.radioHaltPort.haltCauseSeen;
            ref :> environment.shack.stations.emergencyHaltCause;
            ref :> environment.shack.stations.ui.controls.bandChoicePort.actualDialFrequency;
            ref :> environment.shack.stations.transmit.tunePort.setTune; }
        objective {
            verify 'FR-030';
            verify WsjtRustRadioControllerRequirements::'CL-044-10' {
                subject :>> radioController = environment.shack.radioController; }
        }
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
        require WsjtRustShackRequirements::'CL-012-01' { in :>> link = environment.agentShack; }
        require WsjtRustShackRequirements::'CL-012-01' { in :>> link = environment.agentStations; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-016'> 'The page\'s connection lost and back' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def Course {
            doc /* What happens to the page, and what it shows then. In FT4. */
            enum connectionLost {
                doc /* The page loses its connection and comes back: it shows the present state, and
                       nothing is transmitted because of it. */
            }
        }
        in course : Course default Course::connectionLost {
            ref :> environment.operatorShack; ref :> environment.operatorStations;
            ref :> environment.shack.shackUI; ref :> environment.shack.stations.ui;
            ref :> environment.shack.stations.transmit.onAir; }
        objective { verify 'FR-019'; }
    }

    requirement <'FR-028'> 'QSOs worked' {
        subject shack : WsjtRustShack::Shack;
        doc /* When a station's QSO takes a QSO start, the shack MUST carry the QSO on message by
             message, by itself, until it is completed and in the shack log, given up or halted.
             For every station holds: manual is the standard operation. It is always there, whether
             Auto is on or off, and it is complete without Auto. Auto is an additional function:
             while it is on it does by itself what the operator does in manual, and it adds only its
             own rules ('FR-032'). Auto is based on the standard operation, never the other way
             round. Auto calls the station in the top line of Band Activity; in manual the operator
             double-clicks a station, whichever line it stands in, also one without a rank
             ('CL-010-29'). Everything else is the same.
             Ranking filters and orders the stations by the contest selected, else by the
             station's operating strategy, and ranks a station that calls the shack at the top
             ('CL-039-02').
             The contest or the operating strategy says when the QSO gives up its station and after
             how many calls a CQ ends ('CL-010-41').
             The QSO begins by a start alone ('CL-111-02'), goes on by its reply rule
             ('CL-010-02'), follows the protocol of the OperatingMode ('CL-010-48') and ends only as
             'CL-011-04' says; at its completion it hands the shack log its CompletedQSO
             ('CL-085-02'), which the shack log always takes ('CL-010-04'). When the other station
             of a logged QSO shows that he did not copy the shack's last message, a start sends it
             again ('CL-010-42').
             When a QSO is completed, an exact entry of the wanted list with the other station's
             callsign, added before the second in which the QSO ends, is off the list, and a pattern
             stays on it: ranking reports the worked exact entry ('CL-124-03'), and the settings
             take it off the list ('CL-039-01'). The one exception is a write error of the shack
             log: the QSO is then not logged, an exact entry stays on the list, and the ShackUI
             shows it ('CL-010-04'). */
        require WsjtRustQSORequirements::'CL-111-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-011-04' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-085-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-42' { in :>> qso = shack.stations.qso; }
        require WsjtRustShackLogRequirements::'CL-010-04' { in :>> shackLog = shack.shackLog; }
        require WsjtRustManualSelectorRequirements::'CL-010-29' {
            in :>> manualSelector = shack.stations.manualSelector; }
        require WsjtRustQSORequirements::'CL-010-41' { in :>> qso = shack.stations.qso; }
        require WsjtRustStationRequirements::'CL-010-48' { in :>> station = shack.stations; }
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
        enum def Course {
            doc /* What the operator starts or asks for, and what is sent and logged. In FT4 where
                   nothing else is said. */
            enum stationCalled {
                doc /* The operator double-clicks a station that calls CQ. The QSO runs to its end,
                       the page shows each step, and the shack log and the external log each get it
                       once. */
            }
            enum cqWithSplit {
                doc /* The operator calls CQ with the split fakeIt and a Tx offset outside the range
                       in which the audio is played. A station answers in more than one period: the
                       CQ goes on, and nothing is sent to it until he double-clicks it. The QSO is
                       logged once. The dial moves for each transmission and is set back after it.
                       */
            }
            enum emergencyHalt {
                doc /* The operator asks for an emergency halt in the middle of a transmission,
                       before the last message of the QSO: the transmitter is off at once, nothing
                       more is sent, and nothing is logged. */
            }
            enum dxpedition {
                doc /* In FT8 the operator selects the special activity hound and double-clicks the
                       DXpedition: the QSO runs by the Hound's rules to its end and is logged once.
                       */
            }
        }
        in course : Course default Course::stationCalled {
            ref :> shack.stations.ui.bandActivity.manualChoicePort.stationChosen;
            ref :> shack.stations.ui.controls.manualCQPort.startCQ;
            ref :> shack.haltRequestPort.emergencyHaltRequest;
            ref :> shack.stations.operatingModePort.setOperatingMode;
            ref :> shack.stations.strategySelectionPort.setSpecialActivity;
            ref :> shack.settings.split; ref :> shack.stations.transmit.txOffset;
            ref :> shack.stations.ui.controls.bandChoicePort.actualDialFrequency;
            ref :> shack.stations.qso.dialogue; ref :> shack.stations.transmit.onAir;
            ref :> shack.shackLog.records;
            ref :> shack.shackLog.externalLogPort.completedQSO; }
        objective {
            verify 'FR-028';
            verify WsjtRustManualSelectorRequirements::'CL-010-29' {
                subject :>> manualSelector = shack.stations.manualSelector; }
            verify WsjtRustQSORequirements::'CL-024-04' { subject :>> qso = shack.stations.qso; }
        }
    }

    requirement <'FR-032'> 'Auto works the station' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* When the operator switches Auto on at a station, under any operating strategy or
             contest, the shack MUST have that station work one QSO after another by itself,
             calling or calling CQ, until the operator switches Auto off or an emergency halt does.
             What Auto adds to the standard operation of 'FR-028': once a QSO has ended it calls the
             next station by itself, and CQ when idle ('CL-039-05', 'CL-097-08', 'CL-097-11'); it
             leaves a station that has not answered for one that calls the station ('CL-039-36'); it
             chooses the Tx offset of its CQ among the free slots and moves it between the calls
             ('CL-039-09', 'CL-097-05', 'CL-097-13'); it waits when it cannot work the contest
             ('CL-098-08'). What the operator cannot do meanwhile, 'CL-039-35' says. What it does
             when switched on and what switches it off are 'CL-039-22' and 'CL-081-01'; whom to
             call is ranking's ('CL-039-02'), with who hears the station from the spots the band
             picture takes from PSK Reporter ('CL-039-20') over the pskSpots connection
             ('CL-039-27'). */
        require WsjtRustShackRequirements::'CL-008-20' { in :>> shack = environment.shack; }
        require WsjtRustStationRequirements::'CL-081-01' {
            in :>> station = environment.shack.stations; }
        require WsjtRustRankingRequirements::'CL-039-02' {
            in :>> ranking = environment.shack.stations.ranking; }
        require WsjtRustAutoRequirements::'CL-039-22' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-08' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-11' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-35' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-36' { in :>> auto = environment.shack.stations.auto; }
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

    verification <'TC-000-018'>
    'A selection taking effect, and a setting kept over the next start'
    {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def Course {
            doc /* What the operator changes, and what holds then. In FT4 until he selects another
                   OperatingMode. */
            enum bandAndOperatingMode {
                doc /* Another band and OperatingMode are selected: the radio follows, the decoded
                       messages of before are gone from Band Activity, and the output power of that
                       band is set. A band for which nothing was entered shows 100 percent and is
                       set so at the radio, and an output power changed by hand at the radio is set
                       back. */
            }
            enum settingThenNextStart {
                doc /* A setting is changed, and the closing is confirmed during a transmission with
                       Auto on: the transmitter goes off, and the upload to LoTW fails. After the
                       next start the setting, the band, the OperatingMode and the shack log are as
                       before, and Auto is off. */
            }
        }
        in course : Course default Course::bandAndOperatingMode {
            ref :> shack.radioController.sliceTwins.bandChoicePort.chooseBand;
            ref :> shack.stations.operatingModePort.setOperatingMode;
            ref :> shack.stations.ui.bandActivity.rankingPort.rankedList;
            ref :> shack.shackUI.transmitterStatusPort.txPowers;
            ref :> shack.settings.keptTxPowers; ref :> shack.settings.settingsPort.saveShack;
            ref :> shack.settings.stationRecords; ref :> shack.shackLifePort.shackCloseAnswer;
            ref :> shack.stations.transmit.onAir; ref :> shack.stations.autoOn;
            ref :> shack.shackLog.lotwUploadFailures; ref :> shack.shackLog.records; }
        objective {
            verify 'FR-033';
            verify WsjtRustRadioControllerRequirements::'CL-044-10' {
                subject :>> radioController = shack.radioController; }
            verify WsjtRustRadioControllerRequirements::'CL-044-12' {
                subject :>> transmitterTwin = shack.radioController.transmitterTwin; }
        }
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
        enum def Course {
            doc /* What a station does while an external log listens, and what that log gets. */
            enum operating {
                doc /* A station decodes a period, changes its band and logs a QSO. The external log
                       gets, under the Id of the station, each decoded message of that period once
                       as Decode, one Clear and a Status with the new dial frequency at the change
                       of the band, and the QSO once as QSO Logged and then as Logged ADIF, both
                       with the values its record has. */
            }
        }
        in course : Course default Course::operating {
            ref :> environment.externalLog; ref :> environment.externalLogMessages;
            ref :> environment.shack.radioController.sliceTwins.bandChoicePort.chooseBand;
            ref :> environment.shack.shackLog.records;
            ref :> environment.shack.shackLog.externalLogPort.stationStatus;
            ref :> environment.shack.shackLog.externalLogPort.stationDecode;
            ref :> environment.shack.shackLog.externalLogPort.decodesCleared;
            ref :> environment.shack.shackLog.externalLogPort.completedQSO; }
        objective {
            verify 'FR-036';
            verify WsjtRustShackLogRequirements::'CL-040-01' {
                subject :>> link = environment.externalLogMessages; }
            verify WsjtRustShackLogRequirements::'CL-040-04' {
                subject :>> shackLog = environment.shack.shackLog; }
            verify WsjtRustShackLogRequirements::'CL-040-07' {
                subject :>> link = environment.externalLogMessages; }
            verify WsjtRustShackLogRequirements::'CL-040-10' {
                subject :>> shackLog = environment.shack.shackLog; }
            verify WsjtRustShackLogRequirements::'CL-112-05' {
                subject :>> shackLog = environment.shack.shackLog; }
        }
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
        enum def Course {
            doc /* Which QSOs are not yet sent and what TQSL does with them, and what is sent and
                   marked. */
            enum twoCallsigns {
                doc /* QSOs are logged under two callsigns, each with its station location. At the
                       shack's end TQSL gets the QSOs of each callsign by themselves, with that
                       callsign and its station location, and each QSO with the values its record
                       has. Each is marked sent on the UTC day of the shack time. */
            }
            enum failedThenSent {
                doc /* The upload fails after TQSL has signed the QSOs: none is marked sent, and the
                       next start gives the lotwUploadFailure. The next end sends them, though TQSL
                       has signed them before, and the lotwUploadFailure is gone. */
            }
            enum notSigned {
                doc /* TQSL cannot sign one of the QSOs: the others are sent, and the next start
                       gives it as not signed. Once TQSL signs it, it is sent and given no more. */
            }
            enum largeLog {
                doc /* More QSOs than one end of the shack can send, and a new one logged before the
                       next end: the first end stops at the time limit and leaves a
                       lotwUploadFailure (timeLimit); the new one goes first at the next; after
                       further ends all are sent, and the end that sends the last part removes the
                       lotwUploadFailure. After each end exactly the QSOs of the parts TQSL took are
                       marked sent. */
            }
        }
        in course : Course default Course::twoCallsigns {
            ref :> environment.lotwUpload;
            ref :> environment.shack.shackLog.settingsPort.lotwStationLocations;
            ref :> environment.shack.shackLog.shackTimePort;
            ref :> environment.shack.shackLog.callsignLogs;
            ref :> environment.shack.shackLog.records;
            ref :> environment.shack.shackLog.lotwUploadFailures;
            ref :> environment.shack.shackLog.logFilePort.lotwNotSigned;
            ref :> environment.shack.shackLog.logFilePort.lotwNotSignedQSOs; }
        objective {
            verify 'FR-037';
            verify WsjtRustShackLogRequirements::'CL-010-33' {
                subject :>> shackLog = environment.shack.shackLog; }
        }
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

    verification <'TC-000-019'> 'Periods only received, ranked and reported to PSK Reporter' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def Course {
            doc /* What the station does with the periods it receives. In FT4. */
            enum onlyReceiving {
                doc /* Several periods are only received: the messages are decoded, ranked, and
                       reported to PSK Reporter while the operator allows it. A station already
                       reported and decoded again within repeatSeconds is not reported again;
                       decoded again after them, it is. When he switches it off, what still waits is
                       sent, and after it nothing is reported. Nothing is transmitted. */
            }
        }
        in course : Course default Course::onlyReceiving {
            ref :> environment.receiveAudio;
            ref :> environment.shack.stations.ui.bandActivity.rankingPort.rankedList;
            ref :> environment.shack.settings.receptionReportsSent;
            ref :> environment.receptionReports;
            ref :> environment.shack.stations.transmit.onAir; }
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

    verification <'TC-000-020'>
    'A log of two callsigns imported, and the shack\'s callsign changed'
    {
        subject shack : WsjtRustShack::Shack;
        @CaseLevel { level = 3; }
        @ForRegressionTests;
        enum def Course {
            doc /* Which QSOs the shack log holds, and under which callsign of the shack. In FT4. */
            enum logOfTwoCallsigns {
                doc /* A log with QSOs of two callsigns is imported: each QSO is there once, and a
                       station worked before is shown so. The shack's callsign is changed: the new
                       one works with its own log, and is the one in the station's messages and in
                       its reception reports to PSK Reporter. */
            }
        }
        in course : Course default Course::logOfTwoCallsigns {
            ref :> shack.shackLog.logFilePort.logImport; ref :> shack.shackLog.callsignLogs;
            ref :> shack.settings.settingsPort.saveShack; ref :> shack.life;
            ref :> shack.stations.ranking.workedBeforePort.records;
            ref :> shack.stations.ui.bandActivity.rankingPort.rankedList;
            ref :> shack.stations.qso.messageToSendPort.messageToSend;
            ref :> shack.stations.bandPicture.receptionReportPort.receptionReport; }
        objective {
            verify 'FR-034';
            verify 'FR-039';
            verify WsjtRustShackLogRequirements::'CL-010-37' {
                subject :>> shackLog = shack.shackLog; }
            verify WsjtRustShackLogRequirements::'CL-010-18' {
                subject :>> shackLog = shack.shackLog; }
        }
    }
}
