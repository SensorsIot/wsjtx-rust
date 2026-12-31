package WsjtRustNeeds {
    doc /* The operator's needs for the whole shack. These five rules apply across its parts.

           PTT is on only while a tone is generated.
           A halt or a fault switches the tone off at once. A bad SWR or a button press creates an emergency halt. Only a manual action can restart operation after it.
           We strictly follow the protocol of the selected mode.
           A completed QSO creates one log entry. A repeated message creates none.
           Auto calls the top station. In manual, you click a station. Who answers your CQ is answered automatically, the strongest first. Everything else is the same. */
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
        doc /* On one PC the operator MUST be able to work up to six independent stations, one per
             offered slice, each with its own band, OperatingMode, QSO and StationUI. They share
             the transmitter, callsign, settings, shack log and shack time.
             A second start shows the running shack, reports failure or proceeds once the PC is
             free. */
        require WsjtRustShackRequirements::'CL-005-09' { in :>> shack = shack; }
        require WsjtRustShackRequirements::'CL-005-22' { in :>> shack = shack; }
        require WsjtRustShackRequirements::'CL-005-23' { in :>> shack = shack; }
        require WsjtRustRadioControllerRequirements::'CL-009-17' {
            in :>> transmitterTwin = shack.radioController.transmitterTwin; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'FR-029'> 'The stations monitored' {
        subject shack : WsjtRustShack::Shack;
        doc /* The operator MUST see persistent problems with the radio and shack time in the
             ShackUI and problems with reception, decoding and transmission in the affected
             StationUI. This includes a radio mismatch, warnings, retry delays, refusal reasons
             and the last emergency halt cause. The operator also sees an attenuator or a preamp
             that is switched on, a setting and no problem, since it alters which stations are
             heard.
             Unsynchronized shack time prevents new messages from starting on the air but lets one
             in progress finish. Reception continues where possible.
             A radio fault the twins cannot clear triggers an emergency halt across the shack. An
             unconfirmed release requires a Tune check and an SWR fault requires a clean Tune
             before another message can go out. */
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
        require WsjtRustRadioControllerRequirements::'CL-008-22' {
            in :>> sliceTwin = shack.radioController.sliceTwins; }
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
        @ForRegressionTests;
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

    verification <'TC-000-023'>
    'The audio drive brought in order from one transmission to the next, each at one level'
    {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify WsjtRustRadioControllerRequirements::'CL-044-12' {
                subject :>> transmitterTwin = shack.radioController.transmitterTwin; }
            verify WsjtRustRadioControllerRequirements::'CL-044-14' {
                subject :>> transmitterTwin = shack.radioController.transmitterTwin; }
            verify WsjtRustRadioControllerRequirements::'CL-009-06' {
                subject :>> transmitterTwin = shack.radioController.transmitterTwin; }
        }
    }

    requirement <'FR-030'> 'The radio connected' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* The shack MUST reach its radio through the radio controller alone, over serial CAT or
             the planned FlexRadio connection. While the radio is unavailable the shack refuses
             new transmissions and shows why. It restores station settings automatically after a
             recoverable loss. */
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
        require WsjtRustSettingsRequirements::'CL-044-25' {
            in :>> settings = environment.shack.settings; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-000-024'> 'The radio moved to another USB socket' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @ForRegressionTests;
        objective {
            verify 'FR-030';
            verify WsjtRustSettingsRequirements::'CL-044-25' {
                subject :>> settings = environment.shack.settings; }
            verify WsjtRustRadioControllerRequirements::'CL-044-15' {
                subject :>> radioController = environment.shack.radioController; }
            verify WsjtRustRadioControllerRequirements::'CL-044-24' {
                subject :>> link = environment.cat; }
        }
    }

    verification <'TC-000-005'> 'The radio connected, lost and connected again' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @ForRegressionTests;
        objective {
            verify 'FR-030';
            verify WsjtRustRadioControllerRequirements::'CL-044-10' {
                subject :>> radioController = environment.shack.radioController; }
            verify WsjtRustRadioControllerRequirements::'CL-009-09' {
                subject :>> transmitterTwin = environment.shack.radioController.transmitterTwin; }
        }
    }

    requirement <'FR-019'> 'The shack presented to whoever works it' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* The operator MUST have a ShackUI for shared matters and a StationUI for each active
             station. An agent uses the same UIs with the same requests, owners and refusals. By
             agreement, either the operator or one agent works the shack at a time.
             Each BrowserPage receives changes without polling. Reconnecting starts no
             transmission. */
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
        require WsjtRustUIRequirements::'CL-057-04' { in :>> ui = environment.shack.stations.ui; }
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
        require WsjtRustQSORequirements::'CL-010-53' {
            in :>> qso = environment.shack.stations.qso; }
        require WsjtRustShackRequirements::'CL-003-08' { in :>> link = environment.operatorShack; }
        require WsjtRustShackRequirements::'CL-003-08' { in :>> link = environment.operatorStations; }
        require WsjtRustShackRequirements::'CL-012-01' { in :>> link = environment.agentShack; }
        require WsjtRustShackRequirements::'CL-012-01' { in :>> link = environment.agentStations; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-016'> 'The page\'s connection lost and back' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @ForRegressionTests;
        objective {
            verify 'FR-019';
            verify WsjtRustShackRequirements::'CL-003-18' {
                subject :>> link = environment.operatorStations; }
        }
    }

    requirement <'FR-028'> 'QSOs worked' {
        subject shack : WsjtRustShack::Shack;
        doc /* Manual operation MUST be complete without Auto. The operator can choose even an
             unranked station by double-clicking in either list. With Auto on, an accepted choice
             precedes Auto's own next choice.
             The contest or, outside a contest, the station's strategy governs ranking and when to
             give up a call or CQ. Eligible calls to the shack take priority.
             After an accepted QSO start the station carries on message by message until
             completion, abandonment or halt. The existing record counts for the station logged
             last under 'CL-010-51' and 'CL-085-02'. The ShackUI shows a QSO left unlogged by a
             write failure.
             A new record in the current log removes a matching exact wantedList entry if the
             recorded end is at or after the entry's addition, using the start if the end is
             unavailable. A failed or suppressed record removes nothing. Patterns stay. */
        require WsjtRustQSORequirements::'CL-111-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-54' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-011-04' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-085-02' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-42' { in :>> qso = shack.stations.qso; }
        require WsjtRustShackLogRequirements::'CL-010-04' { in :>> shackLog = shack.shackLog; }
        require WsjtRustShackLogRequirements::'CL-010-51' { in :>> shackLog = shack.shackLog; }
        require WsjtRustManualSelectorRequirements::'CL-010-29' {
            in :>> manualSelector = shack.stations.manualSelector; }
        require WsjtRustStationRequirements::'CL-081-04' { in :>> station = shack.stations; }
        require WsjtRustQSORequirements::'CL-010-41' { in :>> qso = shack.stations.qso; }
        require WsjtRustQSORequirements::'CL-010-44' { in :>> qso = shack.stations.qso; }
        require WsjtRustStationRequirements::'CL-010-48' { in :>> station = shack.stations; }
        require WsjtRustStationRequirements::'CL-010-52' { in :>> station = shack.stations; }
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
        require WsjtRustShackRequirements::'CL-005-26' { in :>> shack = shack; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-000-001'> 'A QSO carried on and logged' {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify 'FR-028';
            verify WsjtRustManualSelectorRequirements::'CL-010-29' {
                subject :>> manualSelector = shack.stations.manualSelector; }
            verify WsjtRustQSORequirements::'CL-024-04' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustAutoRequirements::'CL-039-09' {
                subject :>> auto = shack.stations.auto; }
        }
    }

    requirement <'FR-032'> 'Auto works the station' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* When enabled, Auto MUST work successive QSOs as the contest or strategy permits.
             Switching Auto off leaves a QSO in progress. An emergency halt switches Auto off and
             ends the QSO. */
        require WsjtRustShackRequirements::'CL-008-20' { in :>> shack = environment.shack; }
        require WsjtRustStationRequirements::'CL-081-01' {
            in :>> station = environment.shack.stations; }
        require WsjtRustStationRequirements::'CL-081-03' {
            in :>> station = environment.shack.stations; }
        require WsjtRustRankingRequirements::'CL-039-02' {
            in :>> ranking = environment.shack.stations.ranking; }
        require WsjtRustAutoRequirements::'CL-039-22' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-08' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-097-11' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-35' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-36' { in :>> auto = environment.shack.stations.auto; }
        require WsjtRustAutoRequirements::'CL-039-37' { in :>> auto = environment.shack.stations.auto; }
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
        doc /* A setting, contest selection, CountryFile or MostWantedList MUST apply across the
             shack on acceptance, subject to the delays below and 'FR-039'. A band, OperatingMode,
             strategy or special activity choice applies to one station even without its slice.
             Owners refuse disruptive changes. The operator can switch the radio's attenuator.
             Changing radio settings in service reconnects the radio, except when recording a
             discovery. Edits to working frequencies affect an established dial only on a later
             band choice, OperatingMode change, radio settings change or restart.
             Startup restores saved settings, contest, station selections and offsets with a
             suitable dial frequency where available. If the directory is available but holds no
             settings, the operator can look elsewhere before creating new ones. */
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
        require WsjtRustRadioControllerRequirements::'CL-008-23' {
            in :>> sliceTwin = shack.radioController.sliceTwins; }
        require WsjtRustShackRequirements::'CL-045-04' { in :>> shack = shack; }
        require WsjtRustShackRequirements::'CL-119-09' { in :>> shack = shack; }
        require WsjtRustShackRequirements::'CL-005-19' { in :>> shack = shack; }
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

    verification <'TC-000-025'>
    'The attenuator switched by the operator, by hand and in a QSO of Auto'
    {
        subject shack : WsjtRustShack::Shack;
        objective {
            verify WsjtRustRadioControllerRequirements::'CL-008-23' {
                subject :>> sliceTwin = shack.radioController.sliceTwins; }
        }
    }

    verification <'TC-000-018'>
    'The bands offered, a selection taking effect, and a setting kept over the next start'
    {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify 'FR-033';
            verify WsjtRustRadioControllerRequirements::'CL-008-11' {
                subject :>> sliceTwin = shack.radioController.sliceTwins; }
            verify WsjtRustRadioControllerRequirements::'CL-044-10' {
                subject :>> radioController = shack.radioController; }
            verify WsjtRustRadioControllerRequirements::'CL-044-12' {
                subject :>> transmitterTwin = shack.radioController.transmitterTwin; }
        }
    }

    requirement <'FR-034'> 'The shack log updated from a file' {
        subject shack : WsjtRustShack::Shack;
        doc /* The shack MUST support ADIF import through the ShackUI as the sole way to merge an
             outside log. Import adds each new QSO once with its supported fields and adds missing
             confirmations to matching records. The operator sees corrections and omissions.
             Each QSO counts toward WorkedBefore under its recorded station callsign or, if
             unreadable, the current one. Without either the import is refused. Refusal leaves the
             logs intact except for callsign logs written before a write failure. */
        require WsjtRustShackLogRequirements::'CL-010-18' { in :>> shackLog = shack.shackLog; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-035'> 'The shack log given out' {
        subject shack : WsjtRustShack::Shack;
        doc /* The operator MUST be able to export the current callsign's whole log as ADIF or a
             contest's QSOs since its latest selection as a CabrilloFile, without changing the log
             or settings. A contest with no selection on record is refused. */
        require WsjtRustShackLogRequirements::'CL-010-23' { in :>> shackLog = shack.shackLog; }
        require WsjtRustShackLogRequirements::'CL-010-39' { in :>> shackLog = shack.shackLog; }
        require WsjtRustShackLogRequirements::'CL-010-21' { in :>> shackLog = shack.shackLog; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-036'> 'The stations given to the external logs' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* In service the shack MUST present each station as a separate WSJT-X UDP instance to
             each enabled external log. Each open link carries the selected status, decodes, Clear
             on band changes and newly logged station QSOs. An external log cannot command the
             shack. */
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
        doc /* At closing the shack MUST use TQSL to upload pending QSOs to LoTW by callsign where a
             station location is set. Unsigned QSOs wait without blocking signed ones. A
             successful upload or LoTW confirmation settles a record.
             The operator sees missing locations, unsigned QSOs and upload failures across starts.
             Pending records are retried at the next closing where possible. */
        require WsjtRustShackLogRequirements::'CL-010-33' {
            in :>> shackLog = environment.shack.shackLog; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-013'> 'The logged QSOs uploaded to LoTW at the shack\'s end' {
        subject environment : WsjtRustShack::ShackEnvironment;
        objective {
            verify 'FR-037';
            verify WsjtRustShackLogRequirements::'CL-010-33' {
                subject :>> shackLog = environment.shack.shackLog; }
        }
    }

    requirement <'FR-038'> 'The decoded stations reported to PSK Reporter' {
        subject environment : WsjtRustShack::ShackEnvironment;
        doc /* With the operator's permission each station MUST report eligible decodes to PSK
             Reporter. Only reception reports go over this link. Switching reporting off can still
             send queued reports. */
        require WsjtRustBandPictureRequirements::'CL-039-28' {
            in :>> bandPicture = environment.shack.stations.bandPicture; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-019'> 'Periods only received, ranked and reported to PSK Reporter' {
        subject environment : WsjtRustShack::ShackEnvironment;
        @ForRegressionTests;
        objective { verify 'FR-038'; }
    }

    requirement <'FR-039'> 'The shack\'s callsign changed' {
        subject shack : WsjtRustShack::Shack;
        doc /* After a change of callsign the shack MUST start again with the log and
             WorkedBefore of the callsign it starts with, preserving the QSOs under each
             callsign. A settings directory named for the next start supplies that run's
             callsign. */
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
        @ForRegressionTests;
        objective {
            verify 'FR-034';
            verify 'FR-039';
            verify WsjtRustShackLogRequirements::'CL-010-37' {
                subject :>> shackLog = shack.shackLog; }
            verify WsjtRustShackLogRequirements::'CL-010-18' {
                subject :>> shackLog = shack.shackLog; }
        }
    }

    requirement <'FR-040'> 'What happened can be read afterwards' {
        subject shack : WsjtRustShack::Shack;
        doc /* The local journal MUST tell the operator what the operator or agent requested, what
             stations did and why, and what broke a signal. A failed write can lose an event
             without disrupting a QSO or its logging. */
        require WsjtRustShackRequirements::'CL-005-25' { in :>> shack = shack; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-000-022'> 'What was asked, what was done and why, read in the journal' {
        subject shack : WsjtRustShack::Shack;
        objective {
            verify 'FR-040';
            verify WsjtRustShackRequirements::'CL-005-25';
            verify WsjtRustStationRequirements::'CL-081-02' {
                subject :>> station = shack.stations; }
            verify WsjtRustAutoRequirements::'CL-039-38' {
                subject :>> auto = shack.stations.auto; }
            verify WsjtRustQSORequirements::'CL-010-50' { subject :>> qso = shack.stations.qso; }
            verify WsjtRustTransmitRequirements::'CL-111-12' {
                subject :>> transmit = shack.stations.transmit; }
        }
    }
}
