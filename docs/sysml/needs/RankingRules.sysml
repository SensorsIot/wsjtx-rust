package WsjtRustRankingRules {
    doc /* The rules of the ranking, each in this one place. A requirement of a part names the rule
           by its identity and says only what that part does for it. Each title begins with the
           chapter of its rule: Classifier, Ranking, Criteria, OperatingStrategies and Special
           cases. Whom Auto calls stands in the rules of the QSO (WsjtRustQSORules). */
    private import WstxMarks::*;

    requirement <'FR-064'> 'Classifier: the class of an OtherStation' {
        subject shack : WsjtRustShack::Shack;
        doc /* The classifier MUST give each decoded OtherStation exactly one class:
             0 Calls us: it is a WaitingCaller; only 7 Ignored counts more.
             1 Calls CQ: it sends a CQ that we may answer.
             2 Finishing: it ends its QSO with RR73 or 73, and "Treat 73 as CQ" (treat73AsCQ) is
             on.
             3 Wait: we halted it or gave it up less than 10 minutes ago, and all others, such as
             those in a QSO with someone else.
             4 Worked before: its entity ('FR-076') is worked, but not confirmed; not used in a
             Contest.
             5 Confirmed: its entity ('FR-076') is confirmed; in a Contest instead: a
             DuplicateQSO.
             6 Not suitable: below "Minimum SNR (dB)" (minimumSnrDb), its CQ is meant for someone
             else, or the band does not count for the Contest.
             7 Ignored: its callsign or its DXCCEntity is on the ignoreList, or we cannot call
             it. */
        require WsjtRustRankingRequirements::'CL-097-02' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-039-40' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustQSORequirements::'CL-010-55' { in :>> qso = shack.ownStations.qso; }
        require WsjtRustRankingRequirements::'CL-097-15' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-039-39' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-042-01' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-010-13' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-063-04' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-042-09' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-065'> 'Classifier: several classes' {
        subject shack : WsjtRustShack::Shack;
        doc /* If several classes apply, the highest number MUST count, but for the exception that
             'FR-064' names for class 0. */
        require WsjtRustRankingRequirements::'CL-097-02' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-076'> 'Classifier: the entity of an OtherStation' {
        subject shack : WsjtRustShack::Shack;
        doc /* The entity MUST be what the "New ..." criteria of the OperatingStrategy look for,
             such as the DXCCEntity, the zone, the grid or the call. Without a "New ..." criterion
             it is the call on this band in the current OperatingMode. It is worked when none of
             these criteria still finds it new, and confirmed when all of it is confirmed.
             Confirmed is judged like new: for a criterion "on Band" only on this band in the
             current OperatingMode. */
        require WsjtRustRankingRequirements::'CL-042-01' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-010-13' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-066'> 'Ranking: the order of the OtherStations' {
        subject shack : WsjtRustShack::Shack;
        doc /* The OtherStations MUST be sorted by the criteria of the selected OperatingStrategy or
             Contest, from top to bottom. */
        require WsjtRustRankingRequirements::'CL-039-02' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-097-03' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-067'> 'Ranking: the order and the grey in BandActivity' {
        subject shack : WsjtRustShack::Shack;
        doc /* BandActivity MUST show the OtherStations in this order ('FR-066'), the classes 5 to 7
             in grey. */
        require WsjtRustUIRequirements::'CL-010-09' {
            in :>> bandActivity = shack.ownStations.ui.bandActivity; }
        require WsjtRustUIRequirements::'CL-055-04' {
            in :>> bandActivity = shack.ownStations.ui.bandActivity; }
        require WsjtRustRankingRequirements::'CL-055-07' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-068'> 'Criteria: whose they are' {
        subject shack : WsjtRustShack::Shack;
        doc /* Each OperatingStrategy and each Contest MUST have its own criteria. */
        require WsjtRustSettingsRequirements::'CL-216-01' { in :>> settings = shack.settings; }
        require WsjtRustSettingsRequirements::'CL-098-02' { in :>> settings = shack.settings; }
        require WsjtRustRankingRequirements::'CL-097-03' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-069'> 'Criteria: which there are and what comes first' {
        subject shack : WsjtRustShack::Shack;
        doc /* These criteria MUST be available, and this comes first:
             Class: the lower number; always the first criterion.
             New DXCC, New Continent, New CQ Zone, New ITU Zone, New State, New Grid Field (JN),
             New Grid (JN47), New Prefix (DL1), New Call: not worked before; each is also available
             as "on Band".
             Most wanted DXCC entity: the rarer DXCCEntity by the MostWantedList.
             CQ directives, DXCC entities, States, Region: matches what is selected in the setting
             of this name.
             Distance: the farther one.
             Distance in steps of 3000 km, Distance in steps of 500 km: the farther one; those
             within the same step are equal.
             Signal: the stronger one.
             Hears us: a PSKSpot shows that it hears us. */
        require WsjtRustRankingRequirements::'CL-097-03' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-042-01' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustRankingRequirements::'CL-039-10' {
            in :>> ranking = shack.ownStations.ranking; }
        require WsjtRustBandPictureRequirements::'CL-039-20' {
            in :>> bandPicture = shack.ownStations.bandPicture; }
        require WsjtRustUIRequirements::'CL-097-12' { in :>> shackUI = shack.shackUI; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-070'> 'Criteria: what New means' {
        subject shack : WsjtRustShack::Shack;
        doc /* "New" MUST mean: never worked, whatever the band and OperatingMode. */
        require WsjtRustRankingRequirements::'CL-042-01' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-071'> 'Criteria: what New on Band means' {
        subject shack : WsjtRustShack::Shack;
        doc /* "New ... on Band" MUST mean: not worked on this band in the current OperatingMode.
             In a Contest the OperatingMode does not count. */
        require WsjtRustRankingRequirements::'CL-042-01' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-072'> 'Criteria: from when the CallsignLog counts' {
        subject shack : WsjtRustShack::Shack;
        doc /* The CallsignLog MUST count from the date in "Worked since" (workedSince), in a
             Contest from its start. */
        require WsjtRustRankingRequirements::'CL-010-13' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-073'> 'OperatingStrategies: those delivered' {
        subject shack : WsjtRustShack::Shack;
        doc /* The program MUST be delivered with these OperatingStrategies, each with its criteria
             from top to bottom:
             Default: New DXCC, New DXCC on Band, New Call on Band, Distance, Signal.
             New DXCC on Band and Mode: New DXCC, New DXCC on Band, Most wanted DXCC entity,
             Signal.
             POTA/SOTA: New Call on Band, CQ directives (POTA, SOTA), Signal. */
        require WsjtRustSettingsRequirements::'CL-216-01' { in :>> settings = shack.settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-074'> 'OperatingStrategies: the Contests delivered' {
        subject shack : WsjtRustShack::Shack;
        doc /* The Contests MUST be delivered with these criteria from top to bottom:
             WW Digi: New Grid Field on Band, Distance in steps of 3000 km, Signal.
             ARRL Digi: Distance in steps of 500 km, Signal.
             ARRL January VHF, ARRL June VHF, ARRL September VHF, FT8 Activity: New Grid on Band,
             Signal.
             IARU R1 50 MHz MGM, IARU R1 70 MHz MGM: New Grid on Band, Distance, Signal.
             ARRL Field Day: Signal. */
        require WsjtRustSettingsRequirements::'CL-098-02' { in :>> settings = shack.settings; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'FR-075'> 'Special cases: the Hound' {
        subject shack : WsjtRustShack::Shack;
        doc /* For the Hound every message to us MUST count as a call, except RR73 and 73. */
        require WsjtRustRankingRequirements::'CL-039-40' {
            in :>> ranking = shack.ownStations.ranking; }
        @BuildStatus { build = BuildProgress::built; }
    }
}
