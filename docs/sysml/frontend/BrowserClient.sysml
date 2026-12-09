package WstxBrowserClientPart {
    private import ScalarValues::*;
    private import WstxStationLink::BrowserOperations;
    private import WstxStationLink::SpectrumDetail;
    private import WstxOperatorInteraction::OperatorInteractionPort;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    part def BrowserClient {
        doc /* One browser window of a station: it shows the station's views to the operator
             and gives the operator's commands and reads to the station, through web's station
             link. It decides nothing of the station and has no rule of it: whatever it
             offers, an agent can do through MCP, but the commands
             WstxStationCommands::AgentBarredCommand names. It keeps for itself only the
             operator's display choices (FrontendDisplayChoices) and, until it loads again,
             Show all (WstxBandActivityPane::'CL-039-04'). What it does is set off by the
             operator's input
             at the screen (pointer, keys, touch), the station's views, rows and tick on the
             socket, the answers to its LinkExchanges, the socket's opening, loss and silence, and
             the time. */
        @ImplementedIn {
            module = "client/src/frontend/index.html; client/src/frontend/app.js; "
                + "client/src/frontend/contact.js; client/src/frontend/recording.js; "
                + "client/src/frontend/logbook.js; client/src/frontend/style.css; "
                + "client/src/frontend/recording.css";
        }
        attribute displayChoices : FrontendDisplayChoices;
        port station : BrowserOperations {
            doc /* The station, through web: the commands and reads out; the answers, the
                 views, the rows and the tick in. */ }
        port operator : OperatorInteractionPort { doc /* The operator at the screen. */ }
    }

    enum def Theme {
        doc /* day: light. dark: dark. night: dim and warm, for eyes adapted to the dark. */
        enum day;
        enum dark;
        enum night;
    }
    enum def ThemeSwitch {
        doc /* manual: the chosen theme stays. byTime: day and night at two local times.
             bySun: day and night at sunrise and sunset at the station's grid. */
        enum manual;
        enum byTime { @BuildStatus { build = ImplementationStatus::partial; } }
        enum bySun { @BuildStatus { build = ImplementationStatus::partial; } }
    }
    enum def HighlightSlot {
        doc /* The HighlightSlots of Band Activity, in their priority, highest first. */
        enum ownCallsign;
        enum notWorkedBeforeContinent;
        enum notWorkedBeforeContinentBand;
        enum notWorkedBeforeCQZone;
        enum notWorkedBeforeCQZoneBand;
        enum notWorkedBeforeItuZone;
        enum notWorkedBeforeItuZoneBand;
        enum notWorkedBeforeDXCCEntity;
        enum notWorkedBeforeDXCCEntityBand;
        enum notWorkedBeforeGrid;
        enum notWorkedBeforeGridBand;
        enum notWorkedBeforeCallsign;
        enum notWorkedBeforeCallsignBand;
        enum cq { doc /* A CQ, QRZ, 73 or RR73 message (WstxBandActivityPane::'CL-050-02'). */ }
        enum ownCallsignSecond {
            doc /* A message that names the shack's callsign other than as its first callsign
                 (WstxBandActivityPane::'CL-050-02'). */ }
    }
    enum def SortField {
        doc /* What Band Activity is sorted by: its QSOValue, or one of its columns. */
        enum qsoValue;
        enum frequency;
        enum snr;
        enum dt;
        enum 'message';
    }
    attribute def FrontendDisplayChoices {
        doc /* The operator's display choices of one browser for one station: kept in that
             browser's storage for the station's origin, never sent to the station, the same
             in every window of that browser for that station, where an open window takes
             another window's change at its next load; only the operator changes them, and
             they survive a reload and a restart of the station or the browser. A
             choice that cannot be read or kept is its default, and the screen works without
             it. */
        attribute theme : Theme = Theme::dark {
            doc /* The theme (WstxOperatingScreen::'CL-010-16'). */ }
        attribute themeSwitch : ThemeSwitch = ThemeSwitch::manual {
            doc /* How the theme switches (WstxOperatingScreen::'CL-010-16'). */ }
        attribute dayFrom : String = "07:00" {
            doc /* The local time, HH:MM, at which byTime switches to day. */ }
        attribute nightFrom : String = "20:00" {
            doc /* The local time, HH:MM, at which byTime switches to night. */ }
        attribute display : SpectrumDetail = SpectrumDetail::detail {
            doc /* The rows the waterfall asks for (WstxSignalArea::'CL-006-08'). */ }
        attribute sensitivityDb : Integer = 0 {
            doc /* WSJT-X's Zero (WstxSignalArea::'CL-054-02'). */ }
        attribute rangeDb : Integer = 50 {
            doc /* WSJT-X's Gain (WstxSignalArea::'CL-054-02'). */ }
        attribute speed : Real = 1.0 {
            doc /* The waterfall's speed (WstxSignalArea::'CL-054-02'). */ }
        attribute flatten : Boolean = false {
            doc /* Even out the passband (WstxSignalArea::'CL-054-02'). */ }
        attribute spectrumLine : Boolean = false {
            doc /* Show the spectrum above the waterfall (WstxSignalArea::'CL-006-08'). */ }
        attribute signalHeightPx : Integer[0..1] {
            doc /* The height, in CSS pixels, the operator gave the signal area with the
                 divider; absent: the default (WstxSignalArea::'CL-006-08'). */ }
        attribute highlight : HighlightSlot[0..15] {
            doc /* The HighlightSlots that are on (WstxBandActivityPane::'CL-050-02'); by default
                 every HighlightSlot but notWorkedBeforeItuZone, notWorkedBeforeItuZoneBand,
                 notWorkedBeforeGrid, notWorkedBeforeGridBand, notWorkedBeforeCallsign and
                 notWorkedBeforeCallsignBand. */ }
        attribute sortField : SortField = SortField::qsoValue {
            doc /* The order of Band Activity (WstxBandActivityPane::'CL-055-04'). */ }
        attribute sortDescending : Boolean = true {
            doc /* Its direction (WstxBandActivityPane::'CL-055-04'). */ }
        attribute distanceInMiles : Boolean = false {
            doc /* Distances in miles instead of km (WstxBandActivityPane::'CL-010-09'). */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute operatorAlertSound : Boolean = false {
            doc /* The sound of each new OperatorAlert (WstxSettings::'CL-042-07'). */ }
        attribute operatorAlertNotify : Boolean = false {
            doc /* A notification of the browser for each new OperatorAlert
                 (WstxSettings::'CL-042-07'). */ }
        assert constraint ranges {
            sensitivityDb >= -30 and sensitivityDb <= 30 and rangeDb >= 10 and
            rangeDb <= 80 and speed >= 0.5 and speed <= 8.0
        }
    }
}
