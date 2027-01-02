package WsjtRustManualSelectorRequirements {
    doc /* The rules of the manual selector and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-29'> 'The manual selector starts what the operator chooses' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* With Auto off, the manual selector MUST pass each choice it receives straight to the
             QSO: for a DoubleClick ('FR-044') the decoded message of the chosen row whatever its
             class, or StartCQ from the controls. It returns any StartRefused at once over the port
             that received the choice. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-030'>
    'With "After a CQ" and no CQ by hand only a DoubleClick starts, a free-text 73 counts, FT8 and FT4 are alike'
    {
        subject ownStation : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-010-29' { subject :>> manualSelector = ownStation.manualSelector; }
            verify WsjtRustQSORequirements::'CL-010-02' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-12' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-41' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-45' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-01' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-03' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-34' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-011-04' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-111-02' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-54' { subject :>> qso = ownStation.qso; }
            verify WsjtRustRankingRequirements::'CL-097-02' {
                subject :>> ranking = ownStation.ranking; }
        }
    }

    verification <'TC-010-031'> 'A QSO or a CQ ended, and whom the OwnStation still calls' {
        subject ownStation : WsjtRustShack::OwnStation;
        objective {
            verify WsjtRustQSORequirements::'CL-010-41' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-45' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-46' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-010-55' { subject :>> qso = ownStation.qso; }
            verify WsjtRustAutoRequirements::'CL-039-05' { subject :>> auto = ownStation.auto; }
            verify WsjtRustAutoRequirements::'CL-097-08' { subject :>> auto = ownStation.auto; }
            verify WsjtRustAutoRequirements::'CL-097-11' { subject :>> auto = ownStation.auto; }
            verify WsjtRustStationRequirements::'CL-081-01';
            verify WsjtRustQSORequirements::'CL-010-03' { subject :>> qso = ownStation.qso; }
            verify WsjtRustQSORequirements::'CL-011-04' { subject :>> qso = ownStation.qso; }
            verify WsjtRustRankingRequirements::'CL-097-15' {
                subject :>> ranking = ownStation.ranking; }
            verify WsjtRustRankingRequirements::'CL-039-40' {
                subject :>> ranking = ownStation.ranking; }
        }
    }
}
