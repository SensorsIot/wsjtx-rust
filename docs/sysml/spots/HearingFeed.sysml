package WstxHearingFeed {
    private import ScalarValues::*;
    private import WstxTerms::Limits;
    private import WstxSpotsPart::PSKSpotsService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-039-20'> 'Who hears OwnStation' {
        subject pskSpots : PSKSpotsService;
        in ref backend : WstxShack::Backend;
        doc /* While OwnStation runs, spots MUST keep the PSKSpots of the PSK Reporter feed that
             it uses and tell from those that count, at each read, which OtherStations hear
             OwnStation, whether the OtherStation of the QSO in progress hears it and whether
             that OtherStation sends PSKSpots, and mark what the feed cannot tell
             (HearingFeed).
             It starts at station start and ends with the StationRun; until its first
             PSKSpotsConfiguration it answers as while the two switches are not both on.
             Spots follows the last PSKSpotsConfiguration and FeedContext the supervisor gives
             (WstxStationAuthority::'CL-005-08'), at station start and with every change: a
             read is answered by the switches, the shack's callsign, the callsign of the QSO's
             OtherStation, the band and the OperatingMode of the last ones given.
             Spots takes each PSKSpot of a Publish the session with the broker receives
             (WstxFeedSession::'CL-039-27') when it arrives, and the state of that session
             (FeedSession) at the moment of a read.
             A PSKSpot is used when its heardCallsign is the shack's callsign
             (FeedContext::callsign) or its receiver is the callsign of the QSO's OtherStation
             (FeedContext::otherCallsign); every other PSKSpot is dropped, whatever topic it
             came on.
             The time of a PSKSpot is its sentSeconds, or the PCClock at its arrival where
             sentSeconds lies ahead of it. A PSKSpot is recent until its time is
             HearingFeed::heardWindowSeconds old. A PSKSpot counts while it is recent, of
             OwnStation's band and of its OperatingMode: its band is FeedContext::band and its
             operatingMode is FeedContext::operatingMode. Every other PSKSpot does not count;
             without a band of OwnStation none counts. The newest PSKSpot is the one with the
             latest time, and of two with the same time the one that came later.
             Spots keeps at most HearingFeed::heardMax OtherStations that heard the shack's
             callsign, over every band and every OperatingMode, also without a band or an
             OperatingMode; for one more when it is full, it gives up those with no recent
             PSKSpot, then the one with the oldest time.
             An OtherStation hears OwnStation while a PSKSpot whose heardCallsign is the shack's
             callsign and whose receiver is that OtherStation counts (HeardByAnswer::heardBy).
             The HearingCondition of the QSO's OtherStation is heard while such a PSKSpot
             received by the QSO's OtherStation counts, and OtherStationHearing gives the time
             and the SNR of the newest one. It is no while the session with the broker is
             connected (FeedSession), OwnStation has a band, the callsign of the QSO's
             OtherStation forms a filter (WstxFeedSession::'CL-039-27') and no such PSKSpot
             counts. It is unknown in every other case.
             The QSO's OtherStation sends PSKSpots (OtherStationHearing::sendsPSKSpots) while a
             PSKSpot received by it counts, from the shack's callsign or from any other station.
             When the QSO's OtherStation changes or goes, the PSKSpots it received from other
             stations are forgotten; the PSKSpots of the shack's callsign stay, wherever they
             were received.
             When the shack's callsign changes, or the feed is switched off
             (PSKSpotsConfig::enabled), every PSKSpot is forgotten. The end of a session forgets
             no PSKSpot.
             While the two switches are not both on (PSKSpotsConfig::enabled,
             PSKSpotsConfig::'use'), HeardByAnswer gives no callsign and
             OtherStationHearingAnswer no otherStationHearing. What the feed cannot tell spots
             marks on what it gives, so that a reader does not take it for no: inUse is false in
             both answers while the two switches are not both on, and while they are on the
             HearingCondition unknown marks it, as above.
             A ReadHeardBy and a ReadOtherStationHearing are answered at once, from the PSKSpots
             that count at that moment. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxFeedSession::'CL-039-27' {
            in :>> pskSpots = pskSpots;
            in :>> backend = backend;
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def HearingFeed :> Limits {
        doc /* The limits of what is kept of who heard OwnStation. */
        attribute heardWindowSeconds : Integer = 600;
        attribute heardMax : Integer = 256;
    }

    verification <'TC-039-020'> 'Who hears OwnStation, from the feed' {
        subject pskSpots : PSKSpotsService;
        @CaseLevel { level = 1; }
        enum def PSKSpotSource {
            enum otherStationHearsAnother;
            enum ownCallsignAtOtherStation;
            enum ownCallsignElsewhere;
            enum unrelated;
        }
        enum def PSKSpotTime {
            enum past;
            enum ahead { doc /* Needs the source ownCallsignAtOtherStation. */ }
            enum notNewer {
                doc /* Needs the source ownCallsignAtOtherStation, and such a PSKSpot with a
                     later time counted before. */ }
        }
        enum def PSKSpotSNR {
            enum valid;
            enum none { doc /* Needs the source ownCallsignAtOtherStation. */ }
        }
        enum def PSKSpotMatch {
            enum same;
            enum otherBand;
            enum otherOperatingMode {
                doc /* A PSKSpot of FT4 while OwnStation's OperatingMode is ft8. */ }
            enum noOperatingMode {
                doc /* A PSKSpot whose md is neither FT8 nor FT4, such as JT65. */ }
            enum ft4 { doc /* Needs OwnStation's OperatingMode ft4 and a PSKSpot of FT4. */ }
            enum otherLetters {
                doc /* A PSKSpot whose callsigns and md are in small letters and whose band is
                     in capital letters. */ }
        }
        enum def ReadMoment { enum withinWindow; enum afterWindow; enum beforeConfiguration; }
        enum def SwitchChange { enum none; enum useOffAndOn; enum enabledOffAndOn; }
        enum def ContextChange {
            enum none;
            enum otherStationChanged;
            enum otherStationGone;
            enum callsignChanged;
        }
        enum def ContextGiven { enum full; enum noBand; enum otherStationNoFilter; }
        enum def StationsKept {
            enum belowMax;
            enum fullOneOld {
                doc /* Needs the source ownCallsignElsewhere from an OtherStation not kept, with
                     HearingFeed::heardMax OtherStations kept, one of them with no recent
                     PSKSpot. */ }
            enum fullAllRecent {
                doc /* Needs the source ownCallsignElsewhere from an OtherStation not kept, with
                     HearingFeed::heardMax OtherStations kept, each with a recent PSKSpot; the
                     one with the newest time has its PSKSpots on another band than
                     OwnStation's. */ }
        }
        in source : PSKSpotSource default PSKSpotSource::otherStationHearsAnother {
            ref varies :> pskSpots.pskReporter.publish; }
        in bandOperatingMode : PSKSpotMatch default PSKSpotMatch::same {
            ref varies :> pskSpots.pskReporter.publish.payload; }
        in pskSpotTime : PSKSpotTime default PSKSpotTime::past {
            ref varies :> pskSpots.pskReporter.publish.payload; }
        in snr : PSKSpotSNR default PSKSpotSNR::valid {
            ref varies :> pskSpots.pskReporter.publish.payload; }
        in readWhen : ReadMoment default ReadMoment::withinWindow {
            ref varies :> pskSpots.otherStationHearing.read;
            ref variesToo :> pskSpots.heardBy.read; }
        in switchChange : SwitchChange default SwitchChange::none {
            ref varies :> pskSpots.control.configuration; }
        in contextChange : ContextChange default ContextChange::none {
            ref varies :> pskSpots.control.context; }
        in sessionEnds : Boolean default false {
            ref varies :> pskSpots.pskReporter; }
        in context : ContextGiven default ContextGiven::full {
            ref varies :> pskSpots.control.context; }
        in stationsKept : StationsKept default StationsKept::belowMax {
            ref varies :> pskSpots.pskReporter.publish; }
        objective { verify 'CL-039-20'; }
    }
}
