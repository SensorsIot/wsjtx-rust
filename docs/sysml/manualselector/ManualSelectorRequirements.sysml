package WsjtRustManualSelectorRequirements {
    doc /* The rules of the manual selector and their test cases. */
    private import WstxMarks::*;

    requirement <'CL-010-29'> 'The manual selector starts what the operator chooses' {
        subject manualSelector : WsjtRustManualSelector::ManualSelector;
        doc /* With Auto off, the manual selector MUST pass each choice it receives straight to the
             QSO, using the decoded message of the chosen row from either list regardless of rank,
             or StartCQ from the controls. It returns any StartRefused at once over the port that
             received the choice. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-010-030'>
    'After an end only the operator\'s double-click starts, with Auto on a repeat is answered, a 73 in free text counts as his 73, and a QSO after a CQ is the same in FT8 and FT4'
    {
        subject station : WsjtRustShack::OwnStation;
        @ForRegressionTests;
        objective {
            verify 'CL-010-29' { subject :>> manualSelector = station.manualSelector; }
            verify WsjtRustQSORequirements::'CL-010-02' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-12' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-41' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-45' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-01' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-03' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-34' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-42' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-011-04' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-085-02' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-111-02' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-54' { subject :>> qso = station.qso; }
            verify WsjtRustRankingRequirements::'CL-097-02' {
                subject :>> ranking = station.ranking; }
        }
    }

    verification <'TC-010-031'> 'A QSO or a CQ ended, and nothing sent after it' {
        subject station : WsjtRustShack::OwnStation;
        objective {
            verify WsjtRustQSORequirements::'CL-010-41' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-44' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-45' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-010-46' { subject :>> qso = station.qso; }
            verify WsjtRustAutoRequirements::'CL-097-08' { subject :>> auto = station.auto; }
            verify WsjtRustAutoRequirements::'CL-097-11' { subject :>> auto = station.auto; }
            verify WsjtRustStationRequirements::'CL-081-01';
            verify WsjtRustQSORequirements::'CL-010-03' { subject :>> qso = station.qso; }
            verify WsjtRustQSORequirements::'CL-011-04' { subject :>> qso = station.qso; }
            verify WsjtRustRankingRequirements::'CL-097-15' {
                subject :>> ranking = station.ranking; }
        }
    }
}
