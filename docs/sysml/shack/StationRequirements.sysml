package WsjtRustStationRequirements {
    doc /* The rules of a station. */
    private import WstxMarks::*;

    requirement <'CL-024-06'> 'The activity in force' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST give its parts one activityInForce, the selected contest's
             activity even when none, otherwise its own specialActivity. Hound counts as none
             in an OperatingMode without a Hound. A change allowed by 'CL-039-35' updates the
             station's activity and QSO exchange even during a contest, and fieldDay and rtty use
             that exchange. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-081-01'> 'What switches Auto on and off' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST start with Auto off and accept SetAuto without changing a QSO or
             CQ. Only the operator's off request or an emergency halt switches Auto off, leaving
             the reason until Auto comes on again. A request to switch off or a halt while already
             off leaves that reason alone. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-081-02'> 'The acts and the halts of a station given for the journal' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST give the journal the outcome of each station act covered by
             'CL-005-25' and the cause of each station halt. An emergency request goes
             directly to the shack. A band refusal and an attenuator refusal come from the slice
             twin, and a taken act can still fail to start a transmission. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-081-03'> 'Only what Auto may call shown as worth a call' {
        subject station : WsjtRustShack::OwnStation;
        doc /* Of the messages that neither go to the shack nor name it, the station MUST show as
             worth a call only those Auto may call by its own choice ('FR-046'). */
        require WsjtRustRankingRequirements::'CL-055-02' { in :>> ranking = station.ranking; }
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = station.auto; }
        require WsjtRustUIRequirements::'CL-010-09' {
            in :>> bandActivity = station.ui.bandActivity; }
        require WsjtRustUIRequirements::'CL-050-09' {
            in :>> rxFrequency = station.ui.rxFrequency; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    verification <'TC-039-071'> 'Invented pictures of the band keep the two rules for a CQ' {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-081-03';
            verify WsjtRustRankingRequirements::'CL-055-07' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-039-39' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustAutoRequirements::'CL-039-05' { subject :>> auto = station.auto; }
        }
    }

    requirement <'CL-081-04'> 'The operator\'s DoubleClick carried out or the reason given' {
        subject station : WsjtRustShack::OwnStation;
        doc /* With Auto off or on, the station MUST carry out the last DoubleClick ('FR-044')
             with its next transmission, or give the operator the reason why not. A later act of
             the operator or a loss of reception can end the choice. */
        require WsjtRustManualSelectorRequirements::'CL-010-29' {
            in :>> manualSelector = station.manualSelector; }
        require WsjtRustAutoRequirements::'CL-039-05' { in :>> auto = station.auto; }
        require WsjtRustAutoRequirements::'CL-039-36' { in :>> auto = station.auto; }
        require WsjtRustAutoRequirements::'CL-039-37' { in :>> auto = station.auto; }
        require WsjtRustQSORequirements::'CL-111-02' { in :>> qso = station.qso; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-072'>
    'Invented courses of DoubleClicks call the station chosen last or say why not'
    {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-081-04';
            verify WsjtRustManualSelectorRequirements::'CL-010-29' {
                subject :>> manualSelector = station.manualSelector; }
            verify WsjtRustAutoRequirements::'CL-039-05' { subject :>> auto = station.auto; }
            verify WsjtRustAutoRequirements::'CL-039-36' { subject :>> auto = station.auto; }
            verify WsjtRustAutoRequirements::'CL-039-37' { subject :>> auto = station.auto; }
            verify WsjtRustQSORequirements::'CL-111-02' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-54' { subject :>> qso = station.qso; }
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

    requirement <'CL-010-52'> 'What a station sends another can receive' {
        subject station : WsjtRustShack::OwnStation;
        doc /* Every message a station can send, the receive of another station with this program
             MUST give with the text the sender's QSO asked to send, in FT8 and FT4 and at every Tx
             offset of txOffsetRange. This holds for a clear signal in a whole period. The receiver
             knows a hashed callsign, and the angle brackets around it are no difference. It has the
             same activity in force, except that a station that is no Hound receives a Hound's
             message. In FT8 without an activity, a message of types 1 to 3 with /R anywhere in its
             text is not given. */
        require WsjtRustTransmitRequirements::'CL-009-10' { in :>> transmit = station.transmit; }
        require WsjtRustTransmitRequirements::'CL-009-01' { in :>> transmit = station.transmit; }
        require WsjtRustReceiveRequirements::'CL-007-09' { in :>> receive = station.receive; }
        require WsjtRustReceiveRequirements::'CL-007-03' { in :>> receive = station.receive; }
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: lib/ft8/ft8b.f90 (a message of "
                + "types 1 to 3 with /R rejected while ncontest is 0)";
        }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-055'> 'Invented messages sent and received' {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-010-52';
            verify WsjtRustTransmitRequirements::'CL-009-10' {
                subject :>> transmit = station.transmit; }
            verify WsjtRustReceiveRequirements::'CL-007-09' {
                subject :>> receive = station.receive; }
        }
    }

    verification <'TC-010-042'> 'A repeat long after the QSO was logged' {
        subject station : WsjtRustShack::OwnStation;
        objective {
            verify WsjtRustQSORequirements::'CL-010-02' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = station.qso; }
        }
    }

    requirement <'CL-063-03'> 'The operating strategy of a station' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST select one strategy by exact name, falling back to Default at
             startup if the saved one is missing. Unknown or refused choices leave the
             selection alone. During a contest the selection remains and can change, but takes
             effect when the contest ends. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-008-07'> 'Band and OperatingMode selected' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST give an accepted change of OperatingMode to its parts and slice
             twin immediately. Requesting the current mode changes nothing. The slice twin
             owns the band and dial, and neither choice changes another station, transmit
             permission or the cause of a halt ('CL-119-09'). */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-039-074'>
    'Each band is on its own, and an operating strategy holds on every band'
    {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify WsjtRustRankingRequirements::'CL-039-02' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-097-02' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-039-40' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-042-02' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustRankingRequirements::'CL-042-09' {
                subject :>> ranking = station.ranking; }
            verify WsjtRustAutoRequirements::'CL-039-05' { subject :>> auto = station.auto; }
            verify WsjtRustQSORequirements::'CL-010-55' { subject :>> qso = station.qso; }
        }
    }

    verification <'TC-042-010'>
    'A DXCCEntity and a callsign on the ignoreList stay out until the operator takes them off'
    {
        subject shack : WsjtRustShack::Shack;
        @ForRegressionTests;
        objective {
            verify WsjtRustRankingRequirements::'CL-042-02' {
                subject :>> ranking = shack.stations.ranking; }
            verify WsjtRustRankingRequirements::'CL-042-09' {
                subject :>> ranking = shack.stations.ranking; }
            verify WsjtRustRankingRequirements::'CL-042-04' {
                subject :>> ranking = shack.stations.ranking; }
            verify 'CL-045-01' { subject :>> station = shack.stations; }
        }
    }

    requirement <'CL-045-01'> 'The station\'s state kept and taken up' {
        subject station : WsjtRustShack::OwnStation;
        doc /* The station MUST send the settings its StationRecord by letter when a kept value
             changes, even if the settings have no record yet. The record keeps the last known
             band even while the slice is absent, the OperatingMode, strategy name, special
             activity and exchange, Rx and Tx offsets in whole Hz, Tx power, propagation mode and
             the ignoreList. The first band when none was kept and an offset adjusted at startup
             need no write until another change.
             At station startup each value comes from that letter's record, with Tx power and
             propagation mode only when their respective retain switches are on. Without a
             record the station starts in FT8 with Default, offsets of 1500 Hz, an empty
             ignoreList and no special activity, exchange, power or propagation mode, and the
             slice twin supplies the band. A returning slice does not reload the record. */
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
