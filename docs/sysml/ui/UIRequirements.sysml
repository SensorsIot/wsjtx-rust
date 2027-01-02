package WsjtRustUIRequirements {
    doc /* The rules of the ShackUI and of the StationUI, and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-16'> 'The operating screen' {
        subject ui : WsjtRustUI::UI;
        doc /* Each UI MUST give the values as their owners give them, distinguish missing and stale
             values and send the operator's requests to their owners. The agent also reads values
             that the page does not show. The UI must not infer one readiness from another, except
             where 'CL-037-02' says when the receiver is told as not ready. Between updates only
             shack time and the remaining Tune time run on, and both stop advancing on loss of the
             UI's link.
             The operator must be able to read the OwnStation's messages and hit the intended
             control or row at any supported size. On a TouchDevice text keeps its size
             and the page scrolls where it must. On any other device the whole StationUI stays
             in view. The tab and detached window identify the
             OwnStation by letter and band.
             A refusal or failure must say why, even when repeated. The reason appears at the
             relevant field, list or question while open, or in that UI's result until its next
             request, subject to CL-037-02, CL-073-01 and the editor's rules. An outcome given
             as a value appears with that value.
             For each received row of Band Activity and Rx Frequency the StationUI MUST tell the
             operator why it has its highlight, what of its OtherStation is not WorkedBefore and the
             reason ranking gives.
             The StationUI offers the BandOffers in the order given, also takes a DialFrequency
             the operator types, and sends either as ChooseBand.
             While the radio tells its attenuator, the StationUI offers to switch it
             (SetAttenuator), and then the OwnStation's result follows attenuatorRefusal as it does
             bandRefusal after ChooseBand. It shows the preamp only while it is on.
             Once the operator link accepts ChooseBand the OwnStation's result follows
             bandRefusal, possibly still the prior value, until its next request or a complete
             new opening. A link refusal has its own message instead.
             While Auto is on the page disables only what the operator cannot do then
             ('CL-039-35').
             Erase clears Rx Frequency on this page and a double-click clears Band Activity
             too. New rows and periods can appear, and reconnecting restores the opening data. */
        require 'CL-010-08' { in :>> ui = ui; }
        require 'CL-073-01' { in :>> ui = ui; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-057'> 'The attenuator\'s button and the preamp\'s sign' {
        subject ui : WsjtRustUI::StationUI;
        objective { verify 'CL-010-16'; }
    }

    verification <'TC-007-002'> 'The operating screen and its readinesses' {
        subject ui : WsjtRustUI::StationUI;
        objective {
            verify 'CL-010-16';
            verify 'CL-037-04' { subject :>> controls = ui.controls; }
            verify 'CL-050-05' { subject :>> controls = ui.controls; }
            verify 'CL-113-01';
        }
    }

    requirement <'CL-037-03'> 'One Emergency halt always on screen' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST keep Emergency halt reachable even while scrolled or covered by a
             menu, question or settings. The first press there or in a StationUI, including a
             detached one, sends EmergencyHaltRequest for the whole shack immediately without
             confirmation or waiting for another request. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-08'> 'The keyboard' {
        subject ui : WsjtRustUI::UI;
        doc /* The UI MUST support browser keyboard operation without shortcuts for an OwnStation.
             Enter on a focused Band Activity row gives the DXCall alone, and a keyboard menu request offers
             no row action. Esc dismisses the open question or otherwise the overlay, except for
             the mandatory settings question. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-14'> 'The period on the shack time and whether the OwnStation is on the air' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST show periodGonePct as transmit reports it on shack time, without
             advancing it locally. At every width the period indicator tells by onAir whether the
             OwnStation is on the air, independently of period progress and even while
             transmitCondition is unknown. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-111-04'> 'Whether the OwnStation of a detached StationUI may transmit' {
        subject ui : WsjtRustUI::StationUI;
        doc /* While detached, the StationUI MUST show in its window at every width whether the
             OwnStation may transmit. In the frame its tab shows it ('CL-010-30'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-111-026'> 'Transmission distinct from permission and Tune' {
        subject ui : WsjtRustUI::StationUI;
        objective {
            verify 'CL-111-04';
            verify 'CL-010-14' { subject :>> controls = ui.controls; }
        }
    }

    requirement <'CL-017-01'> 'The help' {
        subject ui : WsjtRustUI::StationUI;
        doc /* The StationUI MUST explain pointer, touch and keyboard actions and give the build,
             independent port notice, GPL-3.0-only licence, sources and access to the WSJT-X
             guide. It explains and disables actions that need an ability the radio lacks.
             Stopping Tune or switching Auto off remains possible. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-09'> 'Each decoded message in Band Activity' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* For 'FR-067' Band Activity MUST show on top the callers in the newest RankedList,
             those of class 0 ('FR-064'), also when that list is empty or holds callers alone, and
             below them the other messages of the period shown ('CL-057-03'), with the confidence
             information and the facts and highlight ranking supplies. The operator can tell a
             caller heard in an earlier period from the messages of the period shown.
             The rows of the period take position, class, reason and grey status from the last
             RankedList of that same period that had messages of it, while individual updates
             change facts in place. The row of a caller who has left class 0 since loses only its
             place on top. A DXpedition message appears once for its first result.
             A Fox code row requires Hound activity, showFoxCodes and a nonzero
             code. The operator can distinguish listening from a complete or partial attempt
             with no decodes. */
        require 'CL-010-49' { in :>> bandActivity = bandActivity; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-49'>
    'A row marked whose OtherStation, or a receiver near it, heard the OwnStation' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Band Activity MUST tell the operator when an OtherStation or a receiver in its
             surroundings heard the OwnStation, with the reason from heardByReceivers. A direct
             report takes priority even without a grid square. Marks follow the reports as they
             change or expire. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-048'> 'The marks come, name their reason and go with the spots' {
        subject bandActivity : WsjtRustUI::BandActivity;
        objective { verify 'CL-010-49'; }
    }

    requirement <'CL-057-03'> 'The period shown' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Below the callers on top ('CL-010-09') Band Activity MUST show the last receive
             period alone, also one without a decode, and indicate whether the OwnStation
             transmitted since and whether decoding fell behind. In Hound activity the operator also sees that
             period's Fox verification results.
             A period is identified by source and start, with an empty repeat for a known start,
             or one with such callers alone, preserving its rows across a source change. A
             change of OperatingMode hides the period with its indication that decoding fell
             behind. */
        require 'CL-055-04' { in :>> bandActivity = bandActivity; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-057-04'> 'Nothing of the former band in the message lists' {
        subject ui : WsjtRustUI::StationUI;
        doc /* Once the OwnStation is on another band, the StationUI MUST show nothing of the
             former band, neither in the period of Band Activity with its indications nor in the messages
             of Rx Frequency.
             A message decoded from a period that began before the change counts as one of the
             former band and stays out of Rx Frequency. Band Activity MAY still show such a period
             if nothing of it had come before the change. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-050-013'> 'After a change of band the message lists show the new band alone' {
        subject ui : WsjtRustUI::StationUI;
        objective { verify 'CL-057-04'; }
    }

    verification <'TC-010-044'>
    'One receive period, the contest tally kept, and the OtherStation clicked is the one called'
    {
        subject ui : WsjtRustUI::StationUI;
        objective {
            verify 'CL-010-09' { subject :>> bandActivity = ui.bandActivity; }
            verify 'CL-057-03' { subject :>> bandActivity = ui.bandActivity; }
            verify 'CL-057-04';
            verify 'CL-037-05' { subject :>> bandActivity = ui.bandActivity; }
            verify 'CL-039-31' { subject :>> controls = ui.controls; }
            verify 'CL-039-04';
        }
    }

    requirement <'CL-055-04'> 'The order of Band Activity' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* For the order of 'FR-067' Band Activity MUST wait for the period's RankedList and
             follow it below the callers on top ('CL-010-09'), including partial results.
             A change to an individual RankedMessage cannot reorder the list. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-037-05'> 'What the pointer and the keys do on a row' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* On a click, tap or Enter on a row, Band Activity MUST give the shack log the
             sender's callsign as DXCall with the stationLetter, even under Auto, without
             changing a QSO or transmission. Without a resolved sender it gives no DXCall or menu.
             A DoubleClick or double tap also sends one StationChosen for the first row hit, even
             after a redraw or for a row of any class or none. Its source, message number and
             applicable DXpedition addressee identify the RankedMessage for the manual selector or,
             with Auto on, for Auto.
             With Auto off the other button, or a long press the browser reports as a menu request,
             offers to add or remove in the ignoreList that exact callsign and, on its own, the
             DXCCEntity of the sender where known, by its ignoreEntry: to remove where that entry is
             on the list, else to add. A match by a pattern does not count as an exact entry. The
             offered action stays fixed while the menu is open. With Auto on it offers nothing, and
             switching Auto on closes the menu. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-04'> 'The operating strategy line above Band Activity' {
        subject ui : WsjtRustUI::StationUI;
        doc /* The StationUI MUST distinguish the OwnStation's operating strategy from the
             shack's selected contest and show the current selection, missing continent, ended contest and
             available tally. Choosing a strategy during a contest changes the strategy only if
             clearing the contest succeeds.
             The tally counts the log, not the period. While the same contest selection stands it
             stays through a change of band or OperatingMode.
             The operator can inspect alerts and the ignore list, and can edit the list while
             Auto is off. */
        require 'CL-037-05' { in :>> bandActivity = ui.bandActivity; }
        require 'CL-042-07' { in :>> bandActivity = ui.bandActivity; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-113-01'> 'The rows of Band Activity keep their place' {
        subject ui : WsjtRustUI::StationUI;
        doc /* The StationUI MUST return Band Activity to its top for a new period. Updating a row
             within the period must preserve the operator's scroll position and keyboard focus.
             Neither that nor a line, problem or result that comes or goes elsewhere on the page
             moves the rows under the pointer or changes the scale of the page, so the operator
             calls the OtherStation he aims at. No text is cut off.
             This has two limits. Where the lists have no more height to give, the page may become
             smaller as a whole or, on a TouchDevice, scroll. On a small TouchDevice, where the
             parts stand one below the other and the page scrolls, what comes or goes elsewhere on
             the page may move the rows. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-047'> 'Band Activity stays where the operator scrolled it' {
        subject ui : WsjtRustUI::StationUI;
        objective { verify 'CL-113-01'; }
    }

    requirement <'CL-050-09'> 'Rx Frequency' {
        subject rxFrequency : WsjtRustUI::RxFrequency;
        doc /* Rx Frequency MUST show the messages marked for it and, unless disabled, the
             OwnStation's sent messages, oldest first.
             An opening supplies up to RxFrequencyRows::atOpening recent rows. Only a DoubleClick
             or double tap on a received row with a RankedMessage requests a call, using the
             identity and destination of CL-037-05. If that message is unavailable the page
             reports the refusal without selecting a different OtherStation.
             The page shows the PSK Reporter connection, who hears the OwnStation and whether the
             OtherStation in the QSO hears it. It distinguishes a negative report, missing
             information, an OtherStation that does not report and a lost reception report. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-050-011'> 'The selected Rx Frequency message keeps its source' {
        subject rxFrequency : WsjtRustUI::RxFrequency;
        objective { verify 'CL-050-09'; }
    }

    verification <'TC-010-046'> 'The newest message of Rx Frequency stays in sight' {
        subject rxFrequency : WsjtRustUI::RxFrequency;
        objective {
            verify 'CL-050-09' { subject :>> rxFrequency = rxFrequency; }
        }
    }

    requirement <'CL-037-02'> 'The problems of the OwnStation and the shack in one field' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST tell in one field, also in a detached window, the problems of the
             OwnStation and the sharedProblems, errors before warnings, each readable in full and
             also beside the one it follows from. The OwnStation's are the emergency halt cause,
             ReceiverNotReady, valueNotSetBack of its slice twin, audio trouble, failed external
             logs and the refusals of transmit and of the transmitter twin. The field explains
             recovery where Tune can clear a fault.
             The receiver is told as not ready, once, while sliceLive is false or a shared problem
             has linkMissing as its radioNotReady.
             Five refusals are never told in the field. Of shackTimeNotSynchronized, radioNotReady
             and swrFaultLasts the cause is told by its own value as long as it holds. notApproved
             only says that the transmitter twin refused, whose own reason follows these rules.
             findingEnded is an outcome and no problem ('CL-227-02'). Every other refusal is told
             until transmit clears it.
             A problem that is the present emergency halt cause is told once, with the halt, which
             then gives it in place of the general cause: for swrFault the levelWarning swrFault,
             for radioError keyNotConfirmed and linkError, for radioDiffers valueNotSetBack of the
             transmitter twin and of the OwnStation's slice twin. If the problem outlasts the halt
             cause, it stands by itself.
             Pressing a shared problem with a settingsSection gives ShowSettings.
             Loss of the UI's link takes precedence over the problems, and a reported new build
             offers a reload when connected. With none of these nothing stands in the field. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-059'> 'Each problem told once, errors first, also in a detached window' {
        subject ui : WsjtRustUI::StationUI;
        objective {
            verify 'CL-037-02' { subject :>> controls = ui.controls; }
        }
    }

    requirement <'CL-037-04'> 'The buttons of the controls' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST offer CQ through the manual selector, Tx=Rx, Tune through transmit,
             Halt QSO, Emergency halt and Log again. They show remaining Tune time, an
             SWRFault by a mark on the Tune button, and the special activity including Hound
             verification.
             By the QSO's callsCQ they show whether the OwnStation calls CQ, also with Auto on. With
             Auto off the CQ button gives StartCQ or, while callsCQ is true, HaltQSO.
             Tx=Rx asks the QSO for MoveToRxOffset and starts no transmission.
             While Auto is on the StationUI holds back StartCQ even if requested through the
             agent. Halt QSO stays available.
             Log again asks the shack log to resend and reports whether a QSO was available
             without logging another contact. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-050-05'> 'The calls left, the Hound\'s limit and the QSO logged' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST show that a Hound's limit is reached and after how many more calls
             the OtherStation called is left. The operator must be able to tell a newly logged QSO
             from a QSO already in the log. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-039-31'> 'Auto in the controls' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST let the operator switch Auto on or off and show its reported
             state, why it waits and the periods left of a CQ pause.
             Switching Auto off leaves the QSO alone. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-111-09'> 'The special activity' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST send the special activity and exchange together. A selected
             contest fixes the activity in force but allows the applicable Field Day or RTTY
             exchange to be edited while Auto is off. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-227-01'> 'The shack\'s settings' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST let the operator inspect and change shared settings while
             OwnStations run. The BrowserPage requests the open ShackSettingsSection on its socket and again on
             reconnection, retaining the strategies subscription while editor changes wait. The
             radio list is requested on opening its tab and again on reconnection.
             Unknown values cannot be edited and retained tab values are stale until refreshed.
             Changes go to the owner, with separate requests for collection members and display
             settings shared across OwnStations. A requested tab waits for pending edits and stays
             put on a visible failure until the operator asks again. Refreshes and file actions do not
             hold the tab.
             The page checks input form, sends working frequencies in whole Hz and leaves range
             decisions to the owner. The transmitter twin supplies drive, power and level values,
             and automatic operation prevents manual drive changes.
             Closing the shack suspends edits but leaves tabs, dismissal and Emergency halt
             available. Across a restart or reconnection without a page reload the open tab and
             unfinished text survive, except for a drive now automatic, the new settings question
             and the editor's own rules. On closing, queued setting text returns for the operator
             to finish, except drive and power, and other dropped changes report the stop.
             Unsent edits and waiting changes hold a build reload. The page requests a warning
             before leaving with unsent work except during shutdown.
             An import outcome stays on this page across reconnections and restarts until another
             import or reload, with corrections, omissions and any callsign logs written before
             failure. ADIF and contest Cabrillo exports go to the browser.
             The operator can identify missing LoTWStationLocations and inspect the QSOs supplied
             for records TQSL cannot sign, including how many more remain. The page offers no
             general log record list. */
        require 'CL-097-12' { in :>> shackUI = shackUI; }
        @BuildStatus { build = BuildProgress::built; }
    }

    enum def ShackSettingsSection {
        doc /* Values supplied on request for each section of Settings ('CL-003-08'). */
        enum shack {
            doc /* Given with it: callsign, gridLocator, shackContinent, cqWords, operatorCallsign,
                 qsoComment, retainQSOComment, retainTxPower, retainPropagationMode. */
        }
        enum radio {
            doc /* Given with it: guiClient, flexRadioAddress, flexDiscoveryAddress,
                 flexRegisterPort, split, rememberTuneLevel, workingFrequencies,
                 inputAudioEndpoint, outputAudioEndpoint, audioEndpoints and audioEndpointFailure;
                 of the transmitter twin audioDrives, txPowers, tuneLevels, toneLevel, levelMode,
                 finding and result. */
        }
        enum operating {
            doc /* Given with it: answerCallers, enableAP, decodeDepth, superFoxTolerance,
                 foxVerificationURL. */
        }
        enum mostWantedAndContests {
            doc /* Given with it: mostWantedListInUse, mostWantedAttribution. */
        }
        enum files {
            doc /* Given with it: cabrilloHeader, countryFileStatus, udpTargets, webBind, webOrigin,
                 settingsDirectory, tqslPath; of the shack log lotwNotSignedQSOs. */
        }
        enum pskReporter {
            doc /* Given with it: pskSpotsRead, pskSpotsBroker, receptionReportsSent. */
        }
        enum strategies {
            doc /* Given with it: operatingStrategies, contests, strategiesRevision. */
        }
        enum display {
            doc /* Given with it: none, since displaySettings operates the page. */
        }
    }

    requirement <'CL-227-02'> 'The OwnStation\'s settings' {
        subject controls : WsjtRustUI::Controls;
        doc /* The controls MUST send Tx power and propagation mode together to the
             OwnStation in SetLogFields. Set level asks transmit for FindLevel and shows its refusal. For
             findingEnded, which does not tell whether the finding succeeded, it says that the
             finding has ended and that its result stands in the shack's Settings, which show the
             result of the last LevelFinding of any OwnStation. Retain choices, display settings
             and operating strategies belong to the shack. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-30'> 'The shack\'s frame' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST provide tab A even when inactive and access to each active
             StationUI in a tab or its own window. The tab tells at every width whether its
             OwnStation may transmit, by the transmitCondition that the frame reads from the
             OwnStation's controls. The settings keep the selected OwnStation and window places
             across starts, including places of inactive OwnStations. A kept selection takes
             effect when the OwnStation becomes active unless another choice has intervened.
             Opening a detached window requires the operator's action. If the browser refuses, the
             StationUI explains how to allow it and remains accessible in its tab. Returning or
             closing that window restores tab operation. */
        require 'CL-010-31' { in :>> shackUI = shackUI; }
        require 'CL-037-03' { in :>> shackUI = shackUI; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-021'>
    'The frame, its tabs, its Emergency halt, and the shared problems without an OwnStation'
    {
        subject shackUI : WsjtRustUI::ShackUI;
        objective { verify 'CL-010-30'; verify 'CL-010-31'; verify 'CL-037-03'; }
    }

    requirement <'CL-010-31'> 'The shack\'s own controls' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST show shack time and synchronization, transmitter readings and
             startup and shutdown state. It gives every StationUI the current sharedProblems. Only
             while a BrowserPage shows no StationUI in its frame, the ShackUI tells them itself,
             and the loss of the UI's link and a reported new build as in 'CL-037-02'. A press
             there or ShowSettings opens the settingsSection of the problem. It offers the
             SliceCount only when the radio offers several slices. QSOs reported unwritten stay
             identifiable for the run while the shack supplies them.
             Stopping is unavailable during startup and shutdown. Only an explicit confirmation
             to stop gives ShackCloseAnswer. Closing a page does not request shutdown. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-32'> 'The radio chosen and a slice lost' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* When noRadio becomes true, including on first report, the ShackUI MUST ask for a
             radio without disturbing open settings. It requires a radio list for the choice,
             reports a failed lookup and leaves the configured radio unchanged on a mismatch.
             Each outstanding lost slice needs its own answer by letter on whether to open
             another, and its question goes when the controller removes the letter. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-010-40'> 'The question for new settings' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* While settingsQuestion is pending the ShackUI MUST block ordinary operation on
             each page except during shutdown. Emergency halt and confirmed stop remain
             available. Unsent settings edits are discarded and the question follows the
             settings across reconnection.
             The operator can create settings or explicitly confirm a nonblank directory with
             its revision, with one answer pending at a time. Creation opens settings on the
             answering page once the question clears, while a different directory requires a
             restart. A failure is explained in the question or in the result if the question
             has gone. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-073-01'> 'A request given once' {
        subject ui : WsjtRustUI::UI;
        doc /* Each UI MUST send a request once and show changes as their owner reports them,
             except for drafts in the strategy editor. A missing answer is reported like a
             refusal. Only a log upload resumes after a lost answer, using the original id and
             size and the accepted byte count, and persistent loss ends the attempt.
             Successive edits of a value wait for the preceding outcome and only the latest
             waiting change of each field goes forward. Combined values include pending edits
             and accepted changes still awaiting their values. A later submitted or queued edit
             supersedes an older outcome for that field. Sending a queued edit leaves another
             field's refusal in place.
             Each BrowserPage orders settings requests sharing a revision, using the latest known
             revision and counting accepted changes. Whole Cabrillo headers, external log lists
             and LoTWStationLocations retain their base revision adjusted for the page's own
             changes so outside changes can cause refusal. Separate collection actions stay
             distinct.
             Halts and immediate offset actions bypass waiting edits, with a later offset
             action displacing a waiting edit of that offset. Shutdown prevents queued settings
             requests from being sent on restart. When shutdown drops a request to an OwnStation,
             the UI tells the operator.
             The strategy editor keeps its own order under CL-097-12. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-073-004'> 'Changes made quickly one after the other given in order' {
        subject shack : WsjtRustShack::Shack;
        objective {
            verify 'CL-073-01' { subject :>> ui = shack.shackUI; }
        }
    }

    requirement <'CL-097-12'> 'The operating strategies\' editor' {
        subject shackUI : WsjtRustUI::ShackUI;
        doc /* The ShackUI MUST let the operator edit operating strategies and contest keys
             without selecting them. New strategies come from copying and only the operator's
             own strategies allow renaming or deletion. Resetting a built-in strategy or
             contest keys requires confirmation.
             The editor offers every criterion of 'FR-069' but Class by its name there, for
             operating strategies and contests alike, and the operator chooses them and sets
             their order without typing.
             The editor shows drafts and sends complete entries in edit order, waiting for
             fresh settings after acceptance. Related changes travel together so an invalid
             group need not block a different group. Rejected or unanswered edits keep their
             reasons until superseded or discarded, with failures outside the editor reported
             in the result.
             A pending edit can hold a switch or copy, and an unsuccessful edit leaves the
             entry available for correction. Queued edits wait through link loss but do not go
             through on shutdown. The editor follows an accepted rename, including one
             confirmed by fresh settings after a lost answer. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-097-033'>
    'The criteria of a strategy and of a contest chosen and put in order'
    {
        subject shackUI : WsjtRustUI::ShackUI;
        objective { verify 'CL-097-12'; }
    }

    requirement <'CL-042-07'> 'The OperatorAlerts announced and listed' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* Band Activity MUST show ranking's OperatorAlert history and let the operator clear
             it. The first history received on a connection is silent. For later ids above the
             highest seen on that socket each BrowserPage requests the selected sound when
             visible and notifications even when hidden, as enabled. */
        require 'CL-042-08' { in :>> bandActivity = bandActivity; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-042-08'> 'An OtherStation that calls the shack rings' {
        subject bandActivity : WsjtRustUI::BandActivity;
        doc /* For a new OperatorAlert marked callsOwnStation, Band Activity MUST identify the
             OtherStation calling the shack in the notification and use the distinctive phone
             ring alone under the alert settings. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-006-08'> 'The waterfall' {
        subject waterfall : WsjtRustUI::Waterfall;
        doc /* The waterfall MUST use receive's spectrum, readiness, level and free slot status.
             It shows the senders' callsigns on the decoded signals, in the colour ranking gives
             their messages, while waterfallCallsigns is on.
             The BrowserPage requests detailed or thin rows for the StationUIs it shows
             according to display settings and stops requests for hidden StationUIs or when rows
             are off.
             Changing band, OperatingMode or row detail clears history, while a dial change
             alone preserves it.
             The operator can distinguish missing audio and transmit periods from received
             signals and see level warnings. The page shows current free slots only while rows
             are enabled. */
        require 'CL-054-02' { in :>> waterfall = waterfall; }
        require 'CL-050-01' { in :>> waterfall = waterfall; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-060'>
    'The callsigns stand on their signals in the waterfall and go with the switch'
    {
        subject ui : WsjtRustUI::StationUI;
        objective {
            verify 'CL-006-08' { subject :>> waterfall = ui.waterfall; }
            verify 'CL-050-01' { subject :>> waterfall = ui.waterfall; }
        }
    }

    requirement <'CL-054-02'> 'The waterfall\'s colours' {
        subject waterfall : WsjtRustUI::Waterfall;
        doc /* The waterfall MUST use a stable level scale with each row retaining its flatten
             state. Zero and Gain apply across retained rows. Speed controls the height of a
             received period, which at the same Speed is equal in every OperatingMode.
             These changes and the waterfall height go through shared display settings. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-050-01'> 'The offsets set from the waterfall and the strip' {
        subject waterfall : WsjtRustUI::Waterfall;
        doc /* A plain waterfall click MUST request the Rx offset and, for 'FR-059', Shift-click the
             Tx offset at the indicated frequency. A plain press on a free slot released on a
             slot requests only the Tx offset at the low end of the slot under the release, even
             after a redraw. Other buttons or combinations request neither offset.
             The operator can enter whole Hz or step offsets using the owners' reported values.
             Free asks the QSO for MoveToFreeSlot and a refusal explains why no move was made.
             These actions start no transmission. What Auto bars stands in 'CL-039-35'. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-050-012'>
    'The slot at release, a refused move, and Tx=Rx, Free and Shift-click by hand and with Auto'
    {
        subject ui : WsjtRustUI::StationUI;
        objective {
            verify 'CL-050-01' { subject :>> waterfall = ui.waterfall; }
            verify 'CL-037-04' { subject :>> controls = ui.controls; }
            verify WsjtRustAutoRequirements::'CL-039-35' {
                subject :>> auto = (ui.that as WsjtRustShack::OwnStation).auto; }
        }
    }
}
