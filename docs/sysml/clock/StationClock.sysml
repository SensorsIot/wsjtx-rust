package WstxStationClock {
    private import ScalarValues::*;
    private import SI::s;
    private import WstxClockPart::ClockService;
    private import WstxStationTime::PeriodDecoded;
    private import WstxStationTime::StationHeard;
    private import WstxStationTime::ReadTime;
    private import WstxStationTime::ReadQuality;
    private import WstxStationTime::WindowsTimeCondition;
    private import WstxTimeSource::TimeAnswer;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelNotes::LeftOpen;
    private import WstxTerms::Limits;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-043-01'> 'StationTime kept' {
        subject clock : ClockService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, the clock MUST keep StationTime in step with the
             stations heard on the band, running on the PCClock, and answer every read of it
             at once (TimeBase, ClockCorrectionLifecycle).
             StationTime uses the PCClock: it runs on it, and the ClockCorrection keeps it in
             step with the stations heard; it is the same for every function that keeps
             time; every ReadTime after a change of the ClockCorrection is answered with the
             new one.
             The clock moves its ClockCorrection toward the middle of the stations heard when
             their estimate is evidence, and keeps it otherwise, but for a coarse change of the
             ClockCorrection (CL-043-04).
             At each PeriodDecoded the ClockCorrection follows the estimate made at that same
             PeriodDecoded: with evidence it becomes the ClockCorrection minus the estimate's
             median, but changes by at most maxSlewPerPeriodMs in total within one span; a
             span runs from a whole multiple of PeriodDecoded::periodMs, counted on the PCClock
             from the Unix epoch, to the next, and a PeriodDecoded lies in the span of its
             time on its own periodMs.
             The subtraction of a step does not count in it. The total is kept for the last
             span in which the ClockCorrection moved toward the stations heard; a take-up of a
             step is no such move, and a PeriodDecoded in any other span, also an earlier one
             after a step back or one on another periodMs, starts with the whole budget.
             The clock takes the StationHeards and PeriodDecodeds as Rx control gives them on
             heard (CL-007-13). At the first of them after a step of the PCClock
             (ClockCorrectionLifecycle::pcClockStepped), whatever period it belongs to, the
             clock subtracts the step from a nonzero ClockCorrection, so that StationTime is
             continuous from one observation to the next; until then StationTime moves with
             the PCClock.
             A ClockCorrection then beyond maxStepRestartMs either way is 0; a ClockCorrection
             of 0 stays 0.
             StationTime is coarse from a coarse change of the ClockCorrection (CL-043-04) until the
             next estimate that is evidence; otherwise it is unsynchronized while the latest
             estimate counts (no older than AirClock::maxAgeSeconds on the MonotonicClock
             since its PeriodDecoded, no step of the PCClock noticed since), is evidence and its
             median is beyond txBoundMs either way, and synchronized otherwise.
             The clock notices a step of the PCClock at the first StationHeard, PeriodDecoded,
             ReadTime or ReadQuality after it; until then its state stays as it was.
             The clock is ready while StationTime is synchronized; it gives its
             ClockReadiness on time and on status at station start and with every change of
             the state of ClockCorrectionLifecycle, on each port before it answers a read there
             that shows the new state.
             Until its first ClockReadiness a reader counts the clock as not ready; that
             first one, at station start, says ready, since StationTime starts
             synchronized.
             It answers each ReadTime on the port time, from station start, with StationTime
             of that moment and the values it holds, without waiting for a round of the
             time servers, a TimeAnswer, a PeriodDecoded or any other event.
             It answers each ReadTime also while it is not ready, and the answer names the
             state (StationTime::timeCondition). Such a time is StationTime as the clock holds
             it, and a reader may use it like any other; what a reader must not do on a time
             that is not synchronized is that reader's rule. */
        assume WstxLiveReceive::'CL-007-13' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume 'CL-043-02' { in :>> clock = clock; in :>> backend = backend; }
        assume 'CL-043-04' { in :>> clock = clock; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    state def ClockCorrectionLifecycle {
        doc /* Whether StationTime agrees with the stations heard; at station start it is
             synchronized. A state is reported as the literal of StationTimeCondition of its
             name, in ClockReadiness::condition, StationTime::timeCondition and
             ClockQuality::timeCondition.
             Every Boolean attribute is false at station start.
             An event in a state that has no transition for it leaves the state as it is. */
        ref part clock : ClockService;
        attribute air : AirClock;
        attribute maxSlewPerPeriodMs : Integer = 1000 {
            doc /* The most the ClockCorrection moves toward the stations heard within one
                 span (CL-043-01). */ }
        attribute txBoundMs : Integer = 1000;
        attribute maxStepMs : Integer = 100;
        attribute maxStepRestartMs : Integer = 3000;
        assert constraint ordered {
            maxSlewPerPeriodMs <= txBoundMs and txBoundMs < maxStepRestartMs
        }
        attribute offBeyondBound : Boolean := false {
            doc /* The condition of CL-043-01 for unsynchronized, at a PeriodDecoded, judged
                 after the discard of CL-043-02; so it is false at the first PeriodDecoded after a
                 step. */ }
        attribute pcClockStepped : Boolean := false {
            doc /* True at a StationHeard, a PeriodDecoded, a ReadTime or a ReadQuality when the
                 PCClock has moved by more than maxStepMs against the MonotonicClock
                 since the latest StationHeard or PeriodDecoded. The clock looks at the PCClock
                 when it takes these events. */ }
        attribute coarseDue : Boolean := false {
            doc /* True at a PeriodDecoded at which CL-043-04 corrects StationTime coarsely. */ }
        attribute estimateIsEvidence : Boolean := false {
            doc /* True at a PeriodDecoded whose estimate is evidence (CL-043-02). */ }

        entry; then synchronized;
        state synchronized;
        state unsynchronized;
        state coarse;

        transition foundOff first synchronized accept PeriodDecoded via clock.heard
            if offBeyondBound then unsynchronized;
        transition stillOff first unsynchronized accept PeriodDecoded via clock.heard
            if offBeyondBound then unsynchronized;
        transition foundAgreeing first unsynchronized accept PeriodDecoded via clock.heard
            if not offBeyondBound then synchronized;
        transition estimateAged first unsynchronized accept after (air.maxAgeSeconds) [s]
            then synchronized {
            doc /* The latest estimate stops counting; the time counts from the latest
                 PeriodDecoded. */ }
        transition coarseCorrected first synchronized accept PeriodDecoded via clock.heard
            if coarseDue then coarse;
        transition coarseAgain first coarse accept PeriodDecoded via clock.heard
            if coarseDue then coarse { doc /* The count of the periods starts anew. */ }
        transition confirmedAgreeing first coarse accept PeriodDecoded via clock.heard
            if estimateIsEvidence and not offBeyondBound then synchronized;
        transition confirmedOff first coarse accept PeriodDecoded via clock.heard
            if offBeyondBound then unsynchronized;
        transition steppedAtHeard first unsynchronized accept StationHeard via clock.heard
            if pcClockStepped then synchronized;
        transition steppedAtRead first unsynchronized accept ReadTime via clock.time
            if pcClockStepped then synchronized {
            doc /* The change is given before the read is answered. */ }
        transition steppedAtQuality first unsynchronized accept ReadQuality via clock.status
            if pcClockStepped then synchronized {
            doc /* The change is given before the read is answered. */ }
    }

    attribute def TimeBase {
        doc /* The ClockCorrection that StationTime starts with. */
        attribute startClockCorrectionMs : Integer = 0 {
            doc /* The ClockCorrection at station start. */ }
    }

    verification <'TC-043-002'> 'The ClockCorrection and the condition of StationTime' {
        subject clock : ClockService;
        @CaseLevel { level = 1; }
        enum def EstimateKind {
            enum noEvidence; enum evidenceWithinBound; enum evidenceBeyondBound;
        }
        enum def InOnePeriod {
            enum onePeriodDecoded;
            enum twoMoves {
                doc /* Needs two PeriodDecodeds in one span, each with an estimate that is
                     evidence beyond ClockCorrectionLifecycle::maxSlewPerPeriodMs. */ }
            enum moveThenTakeUp {
                doc /* Needs, in one span, a PeriodDecoded with an estimate that is evidence
                     beyond ClockCorrectionLifecycle::maxSlewPerPeriodMs, a step of the PCClock
                     taken up, and a second such PeriodDecoded. */ }
        }
        enum def AfterEstimate {
            doc /* What follows the estimate: no PeriodDecoded for a time, or the next
                 PeriodDecoded with its own estimate. */
            enum noneBelowMaxAge;
            enum noneBeyondMaxAge {
                doc /* Needs an estimate that is evidence beyond
                     ClockCorrectionLifecycle::txBoundMs. */ }
            enum nextStillOff {
                doc /* Needs an estimate that is evidence beyond
                     ClockCorrectionLifecycle::txBoundMs; the next one is too. */ }
            enum nextAgreeing {
                doc /* Needs an estimate that is evidence beyond
                     ClockCorrectionLifecycle::txBoundMs; the next one is evidence within
                     it. */ }
        }
        enum def StepAfterEstimate {
            enum noStep;
            enum atZero { doc /* Needs the estimate noEvidence: the ClockCorrection 0. */ }
            enum atNonzero {
                doc /* Needs an earlier estimate that is evidence beyond
                     ClockCorrectionLifecycle::txBoundMs. */ }
            enum beyondRestart {
                doc /* Needs an earlier estimate that is evidence, and a step whose
                     subtraction leaves the ClockCorrection beyond
                     ClockCorrectionLifecycle::maxStepRestartMs. */ }
        }
        enum def ReadMoment {
            enum afterObservation;
            enum atStationStart;
            enum afterStepBeforeObservation {
                doc /* Needs stepAfterEstimate atNonzero. */ }
            enum qualityBeforeObservation {
                doc /* Needs stepAfterEstimate atNonzero. */ }
        }
        enum def TakeUp {
            enum stationHeard;
            enum periodDecoded {
                doc /* Needs stepAfterEstimate atNonzero and no StationHeard between the step
                     and the PeriodDecoded. */ }
        }
        ref clockCorrection : ClockCorrectionLifecycle;
        in estimate : EstimateKind default EstimateKind::evidenceWithinBound {
            ref varies :> clock.heard.heard; }
        in perPeriod : InOnePeriod default InOnePeriod::onePeriodDecoded {
            ref varies :> clock.heard.done; ref variesToo :> clockCorrection.pcClockStepped; }
        in periodMs : Integer :> clock.heard.done.periodMs default 15000 {
            doc /* 7500 needs two PeriodDecodeds 7500 ms apart, each with an estimate that is
                 evidence beyond ClockCorrectionLifecycle::maxSlewPerPeriodMs. */ }
        in afterEstimate : AfterEstimate default AfterEstimate::noneBelowMaxAge {
            ref varies :> clockCorrection.estimateAged; ref variesToo :> clock.heard.done; }
        in stepAfterEstimate : StepAfterEstimate default StepAfterEstimate::noStep {
            ref varies :> clockCorrection.pcClockStepped; }
        in read : ReadMoment default ReadMoment::afterObservation {
            ref varies :> clock.time.read; ref variesToo :> clock.status.read; }
        in takeUp : TakeUp default TakeUp::stationHeard {
            ref varies :> clock.heard.heard; ref variesToo :> clock.heard.done; }
        objective { verify 'CL-043-01'; }
    }

    requirement <'CL-043-02'> 'Estimate from the stations heard' {
        subject clock : ClockService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, the clock MUST estimate how far StationTime is off
             from the stations heard, anew with every PeriodDecoded that Rx control gives (AirClock,
             AirEstimate).
             The time of a StationHeard and of a PeriodDecoded is the PCClock when the clock
             takes it.
             An observation is a StationHeard whose callsign is not the shack's callsign
             (OwnCallsign, letter case ignored), whose snrDb is at least minSnrDb, whose dtMs
             is at most maxDTMs either way, and which is at most windowSeconds older than the
             PeriodDecoded.
             A station is its callsign, letter case ignored; a station's vote is the median of
             its observations' dtMs in the window, for an even count the floor of the mean
             of the middle two, plus the ClockCorrection at the PeriodDecoded.
             The estimate's median is the median of the votes, for an even count the floor
             of the mean of the middle two.
             The estimate is evidence when it has at least minStations votes and the larger
             of plus and minus is at least sameSidePct percent of all votes.
             A PeriodDecoded without a vote leaves no estimate.
             The first StationHeard or PeriodDecoded after a step of the PCClock discards the
             observations and the estimate; such a StationHeard, when it is an observation,
             is then the first one after it.
             Rx control's readiness on heard changes nothing in the clock; the clock estimates
             only at a PeriodDecoded.
             The clock keeps the latest estimate, also after it stops counting, until the next
             PeriodDecoded or the discard after a step; ClockQuality::air gives it with its age on
             the MonotonicClock since its PeriodDecoded, and is absent while there is
             none.
             The estimate at a PeriodDecoded is made from the observations of the windowSeconds
             before it, the StationHeards of the period whose decoding that PeriodDecoded ends
             among them. */
        assume WstxLiveReceive::'CL-007-13' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    attribute def AirClock :> Limits {
        doc /* The limits of the estimate of the ClockCorrection from the stations heard on the
             air. */
        attribute minSnrDb : Integer = -20;
        attribute maxDTMs : Integer = 3000;
        attribute windowSeconds : Integer = 120;
        attribute sideMarginMs : Integer = 100;
        attribute minStations : Integer = 4;
        attribute sameSidePct : Integer = 80;
        attribute maxAgeSeconds : Integer = 60;
        assert constraint sound { minStations >= 2 and sameSidePct > 50 }
    }

    verification <'TC-043-001'> 'The estimate from stations with known DT' {
        subject clock : ClockService;
        @CaseLevel { level = 1; }
        enum def StationCount {
            enum atLeastMinStations;
            enum fewerThanMinStations { doc /* At least two, for the side mixed. */ }
            enum none { doc /* No StationHeard in the window: side and perStation do not act. */ }
        }
        enum def VoteSide { enum mixed; enum allLater; enum allEarlier; enum withinMargin; }
        enum def PerStation { enum several; enum one; }
        enum def StepThen { enum noStep; enum stationHeardFirst; enum periodDecodedFirst; }
        enum def HeardKind {
            enum observations;
            enum withOneNoObservation {
                doc /* One StationHeard more that is no observation: its callsign the shack's
                     callsign, its snrDb below minSnrDb, its dtMs beyond maxDTMs, or older than
                     windowSeconds, which CL-043-02 takes alike: the estimate as without it. */ }
        }
        ref clockCorrection : ClockCorrectionLifecycle;
        in stations : StationCount default StationCount::atLeastMinStations {
            ref varies :> clock.heard.heard.callsign; }
        in heardKind : HeardKind default HeardKind::observations {
            ref varies :> clock.heard.heard; ref variesToo :> clock.status.ownCallsign; }
        in side : VoteSide default VoteSide::mixed { ref varies :> clock.heard.heard.dtMs; }
        in perStation : PerStation default PerStation::several {
            ref varies :> clock.heard.heard; }
        in earlierEvidence : Boolean default false {
            ref varies :> clock.heard.done;
            doc /* true needs an earlier PeriodDecoded whose estimate is evidence with a median
                 other than 0, so that each vote shows the ClockCorrection added. */ }
        in step : StepThen default StepThen::noStep {
            ref varies :> clockCorrection.pcClockStepped; ref variesToo :> clock.heard.heard;
            ref variesAlso :> clock.heard.done; }
        objective { verify 'CL-043-02'; }
    }

    requirement <'CL-043-04'> 'StationTime set coarsely from the rhythm of the band' {
        subject clock : ClockService;
        in ref backend : WstxShack::Backend;
        doc /* When the transmissions on the band are not decoded because the PCClock is far
             off, the clock MUST put the period starts of StationTime on the rhythm of those
             transmissions, and count StationTime as coarse until an estimate from the
             stations heard is evidence (CoarseRule, ClockCorrectionLifecycle).
             At each PeriodDecoded the clock looks in the BandAudio that Rx control gave just
             before it, of the same period (CL-007-13), for the rhythm's period start: the
             moment at which the period of the transmissions in that audio starts, their
             start less the nominal start of the OperatingMode of PeriodDecoded::periodMs
             (WstxModeProcessing::OperatingModeFigures), in FT8 as in FT4.
             It finds the rhythm's period start, within CoarseRule::foundWithinMs of the
             stations' period start, in every BandAudio that contains, in noise as
             WstxDecode::DecodeQuality makes it, at least one transmission of that
             OperatingMode, each at or above the strong level of DecodeQuality
             (ft8StrongSnrDb, ft4StrongSnrDb) and each starting at a DT from the first to the
             last of DecodeQuality::levelDTS against one period start, the stations' period
             start. It finds none in a BandAudio without transmissions; in any other
             BandAudio it may find one or none.
             A period is unheard when the rhythm's period start was found in its BandAudio
             and no StationHeard came after the PeriodDecoded before it, or after station
             start for the first.
             The coarse change of the ClockCorrection is due at a PeriodDecoded when all of these
             are true: no estimate of CL-043-02 has been evidence since station start, the
             present PeriodDecoded's among them; the last CoarseRule::unheardPeriods
             PeriodDecodeds, the present one among them, end unheard periods and have one
             periodMs; the rhythm's period starts of those
             periods lie within CoarseRule::agreeWithinMs of one another, whole periods
             apart not counted; and the rhythm's period start of the present period lies
             more than ClockCorrectionLifecycle::txBoundMs from StationTime's period start.
             Where those periods' rhythms do not agree, nothing happens.
             The ClockCorrection then changes by the distance from StationTime's period start
             to the rhythm's period start of the present period, the nearer way round: at
             most half a period either way, so that the time of day stays the PCClock's
             within half a period; maxSlewPerPeriodMs does not bound it.
             StationTime is then coarse until a PeriodDecoded brings an estimate of
             CL-043-02 that is evidence: within txBoundMs StationTime is synchronized, beyond
             it unsynchronized, and CL-043-01 moves it on.
             Only PeriodDecodeds after a coarse change of the ClockCorrection count for the next
             one, which follows by the same rule while no estimate has been evidence.
             The PCClock is never set. */
        assume WstxLiveReceive::'CL-007-13' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        assume 'CL-043-02' { in :>> clock = clock; in :>> backend = backend; }
        @LeftOpen {
            what = "How the clock finds the rhythm's period start in a BandAudio; the limit: "
                + "it finds it as CL-043-04 states, within CoarseRule::foundWithinMs.";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def CoarseRule :> Limits {
        doc /* When the clock corrects StationTime coarsely, and how near (CL-043-04). */
        attribute unheardPeriods : Integer = 4 {
            doc /* How many PeriodDecodeds of unheard periods, one after the other, come
                 before the coarse change of the ClockCorrection. */ }
        attribute foundWithinMs : Integer = 500 {
            doc /* The rhythm's period start that the clock finds lies within this of the
                 stations' period start, either way. The clock's own value. */ }
        attribute agreeWithinMs : Integer = 2 * foundWithinMs {
            doc /* The rhythm's period starts of the counted periods lie within this of one
                 another: two that each lie within foundWithinMs of one period start
                 always do. */ }
    }

    verification <'TC-043-006'> 'The coarse change of the ClockCorrection' {
        subject clock : ClockService;
        @CaseLevel { level = 1; }
        enum def BandBefore {
            enum unheardSignals {
                doc /* CoarseRule::unheardPeriods PeriodDecodeds, each BandAudio as
                     CL-043-04 names the audio in which the rhythm is found, the stations'
                     period start more than txBoundMs plus CoarseRule::foundWithinMs from
                     StationTime's, and no StationHeard: the coarse change of the
                     ClockCorrection. */ }
            enum noTransmissions {
                doc /* BandAudio without transmissions: nothing happens. */ }
            enum decodedBefore {
                doc /* An estimate that was evidence since station start: nothing happens. */ }
            enum withinBound {
                doc /* The stations' period start less than txBoundMs less
                     CoarseRule::foundWithinMs from StationTime's: nothing happens. */ }
            enum fewerPeriods {
                doc /* A StationHeard in one of the periods: nothing happens. */ }
            enum notAgreeing {
                doc /* The stations' period start moves, between two of the periods, by more
                     than CoarseRule::agreeWithinMs plus twice foundWithinMs: nothing
                     happens. */ }
            enum periodMsChanged {
                doc /* The periodMs changes within the periods: nothing happens. */ }
        }
        enum def AfterCoarse {
            enum none;
            enum evidenceWithin { doc /* Needs unheardSignals: synchronized. */ }
            enum evidenceBeyond { doc /* Needs unheardSignals: unsynchronized. */ }
            enum stillUnheard {
                doc /* Needs unheardSignals and then CoarseRule::unheardPeriods more
                     unheard periods whose stations' period start lies more than txBoundMs
                     plus foundWithinMs from StationTime's: a further coarse change of the
                     ClockCorrection. */ }
        }
        in band : BandBefore default BandBefore::unheardSignals {
            ref varies :> clock.heard.bandAudio; ref variesToo :> clock.heard.heard;
            ref variesAlso :> clock.heard.done; }
        in afterCoarseChange : AfterCoarse default AfterCoarse::none {
            ref varies :> clock.heard.heard; ref variesToo :> clock.heard.done; }
        in periodMs : Integer :> clock.heard.done.periodMs default 15000 {
            doc /* 7500: the rhythm of FT4, at its strong level. */ }
        objective { verify 'CL-043-04'; }
    }

    requirement <'CL-009-05'> 'The PCClock watched' {
        subject clock : ClockService;
        doc /* While the station runs, the clock MUST measure the PCClock against a time
             server and warn the operator when the PCClock is off, when no server answers,
             or when the ClockCorrection is large although the PCClock is right
             (TimeServerCheck, WarningRule).
             A round starts at station start and again roundPauseSeconds after the previous
             round has ended.
             In a round the clock sends a TimeRequest on timeSource to the servers in the
             order of servers until one answers validly, and waits answerWaitMs from sending
             for each answer.
             A TimeAnswer is not valid when it is shorter than 48 bytes, its Leap Indicator is
             3, its Mode is not 4, its Stratum is outside 1 to 15, its Transmit Timestamp is 0,
             or its Originate Timestamp is not the request's Transmit Timestamp.
             An invalid TimeAnswer is ignored and the wait for that server goes on; a server
             is skipped when its wait ends without a valid TimeAnswer or its name cannot be
             resolved; a TimeAnswer after its wait never counts.
             The offset and the round trip are those of the source, the Destination
             Timestamp being the request's Transmit Timestamp plus the time elapsed on the
             MonotonicClock, so that a step of the PCClock between the TimeRequest and
             its TimeAnswer does not change the offset; a negative round trip is 0.
             A round without a valid answer keeps the previous reading.
             A reading counts while its age, in whole ms on the MonotonicClock since its
             TimeAnswer, is at most TimeServerCheck::maxAgeSeconds.
             After a step of the PCClock the reading is kept with its growing age, and it
             counts for ntpUnreachable until it is older than maxAgeSeconds; no round starts
             because of the step.
             The clock notices a step of the PCClock for ClockQuality::pcClockCondition at the
             first ReadQuality after it; until then that condition stays as it was.
             The result is used for the warnings only.
             The clock answers each ReadQuality on the port status, from station start, with
             how well StationTime is known at that moment (ClockQuality), from the values it
             holds and without waiting for a round of the time servers, a TimeAnswer, a
             PeriodDecoded or any other event; timeServer is the latest valid reading, absent
             before the first, its ageMs counted on the MonotonicClock since its
             TimeAnswer.
             windowsTime is the condition of the Windows time service W32Time, read at each
             ReadQuality from the service control manager without administrator rights; the
             clock never starts or configures the service.
             windowsTime is running while the service's dwCurrentState is SERVICE_RUNNING,
             whatever its dwStartType; in every other dwCurrentState (SERVICE_STOPPED,
             SERVICE_START_PENDING, SERVICE_STOP_PENDING, SERVICE_CONTINUE_PENDING,
             SERVICE_PAUSE_PENDING, SERVICE_PAUSED) it is disabled when its dwStartType is
             SERVICE_DISABLED and stopped otherwise; it is unknown when the service cannot be
             opened or queried (absent, no rights) or the PC runs no Windows, and in every
             other case.
             ClockQuality::warning is the first of the following whose condition is met, in
             this order, and absent when none is met.
             pcClockOff: while pcClockCondition is unsynchronized.
             ntpUnreachable: while a round that has ended since station start asked a server
             and no reading counts.
             stationsOff: while pcClockCondition is synchronized and the ClockCorrection is
             beyond WarningRule::stationsOffMs either way.
             No two neighbouring ones can both apply, since pcClockCondition is synchronized
             or unsynchronized only while a reading counts. */
        @FollowsSource { reference = "RFC 4330, SNTP version 4"; }
        @DiffersFromSource {
            what = "RFC 4330 takes the Destination Timestamp from the client's clock when the "
                + "answer arrives; the clock takes it as the request's Transmit Timestamp plus "
                + "the time elapsed on the MonotonicClock, so that a step of the PCClock "
                + "between the TimeRequest and its TimeAnswer does not change the offset "
                + "(CL-009-05).";
        }
        @DiffersFromSource {
            what = "RFC 4330 asks a client to lengthen its poll interval by exponential "
                + "back-off, above all when a server does not answer (section 10), and to stop "
                + "asking a server whose answer has Stratum 0 while another server is "
                + "available (section 8); the clock starts a round roundPauseSeconds after the "
                + "previous one whatever the answers, and asks in each round the servers in "
                + "the order of its list, also one that answered with Stratum 0 (CL-009-05).";
        }
        @BuildStatus { build = ImplementationStatus::implemented; }
        @ImplementedIn {
            module = "server/src/clock/clock.rs; server/src/clock/air.rs; "
                + "server/src/main.rs";
        }
    }

    state def TimeServerCheck {
        doc /* Whether the PCClock agrees with the time server. A state is reported as the
             literal of PCClockCondition of its name, in ClockQuality::pcClockCondition.
             Every Boolean attribute is false at station start.
             An event in a state that has no transition for it leaves the state as it is. */
        ref part clock : ClockService;
        attribute servers : String[0..*] ordered
            = ("ch.pool.ntp.org", "time.windows.com", "pool.ntp.org") {
            doc /* The environment variable WSTX_SNTP_SERVERS, read once at station start,
                 gives another list: names separated by commas, blanks around a name
                 trimmed, empty names dropped; a value with no name is the empty list. Unset
                 or unreadable (not Unicode), it gives this list. An empty list asks no
                 server. */ }
        attribute maxOffsetMs : Integer = 500;
        attribute maxAgeSeconds : Integer = 600;
        attribute roundPauseSeconds : Integer = 60;
        attribute answerWaitMs : Integer = 1500;
        attribute validAnswer : Boolean := false {
            doc /* True for a TimeAnswer that is valid and comes within its wait
                 (CL-009-05). */ }
        attribute offsetWithin : Boolean := false {
            doc /* True when the offset of that TimeAnswer is at most maxOffsetMs either
                 way. */ }
        attribute pcClockStepped : Boolean := false {
            doc /* True at a ReadQuality when the PCClock has moved by more than
                 ClockCorrectionLifecycle::maxStepMs against the MonotonicClock since the
                 reading was taken. */ }

        entry; then unknown;
        state unknown;
        state synchronized;
        state unsynchronized;

        transition agreedUnknown first unknown accept TimeAnswer via clock.timeSource
            if validAnswer and offsetWithin then synchronized;
        transition agreedSynchronized first synchronized accept TimeAnswer
            via clock.timeSource if validAnswer and offsetWithin then synchronized;
        transition agreedUnsynchronized first unsynchronized accept TimeAnswer
            via clock.timeSource if validAnswer and offsetWithin then synchronized;
        transition offUnknown first unknown accept TimeAnswer via clock.timeSource
            if validAnswer and not offsetWithin then unsynchronized;
        transition offSynchronized first synchronized accept TimeAnswer via clock.timeSource
            if validAnswer and not offsetWithin then unsynchronized;
        transition offUnsynchronized first unsynchronized accept TimeAnswer
            via clock.timeSource if validAnswer and not offsetWithin then unsynchronized;
        transition agedSynchronized first synchronized accept after (maxAgeSeconds) [s]
            then unknown { doc /* The time counts from the latest reading. */ }
        transition agedUnsynchronized first unsynchronized accept after (maxAgeSeconds) [s]
            then unknown { doc /* The time counts from the latest reading. */ }
        transition steppedSynchronized first synchronized accept ReadQuality via clock.status
            if pcClockStepped then unknown {
            doc /* The answer to that read shows the new state. */ }
        transition steppedUnsynchronized first unsynchronized accept ReadQuality
            via clock.status if pcClockStepped then unknown {
            doc /* The answer to that read shows the new state. */ }
    }

    attribute def WarningRule :> Limits {
        doc /* The limit of the ClockCorrection beyond which the ClockWarning stationsOff is
             given. */
        attribute stationsOffMs : Integer = 500;
    }

    verification <'TC-006-003'> 'The measurement against a time server' {
        subject clock : ClockService;
        @CaseLevel { level = 3; }
        enum def ServerList {
            enum defaultList; enum otherList;
            enum emptyList {
                doc /* No server is asked and no TimeAnswer comes: offsetWithin and readingAge
                     do not act. */ }
        }
        enum def StepKind { enum noStep; enum afterTimeAnswer; enum duringTimeRequest; }
        enum def Round {
            enum laterRound;
            enum duringFirst {
                doc /* Read before the first TimeAnswer: offsetWithin and readingAge do not
                     act. */ }
        }
        enum def ReadingAge {
            enum renewed;
            enum keptAfterFailedRound {
                doc /* Needs a valid TimeAnswer, then a round without one. */ }
            enum agedFromSynchronized {
                doc /* Needs a valid TimeAnswer, then rounds without one for longer than
                     TimeServerCheck::maxAgeSeconds. */ }
            enum agedFromUnsynchronized {
                doc /* Needs offsetWithin false, then rounds without a valid TimeAnswer for
                     longer than TimeServerCheck::maxAgeSeconds. */ }
        }
        ref check : TimeServerCheck;
        in offsetWithin : Boolean default true { ref varies :> clock.timeSource.answer; }
        in serverList : ServerList default ServerList::defaultList {
            ref varies :> check.servers; }
        in step : StepKind default StepKind::noStep { ref varies :> check.pcClockStepped; }
        in stationsEvidence : Boolean default false {
            ref varies :> clock.heard.done;
            doc /* true needs an estimate that is evidence and moves the ClockCorrection beyond
                 WarningRule::stationsOffMs. */ }
        in round : Round default Round::laterRound { ref varies :> clock.timeSource.request; }
        in readingAge : ReadingAge default ReadingAge::renewed {
            ref varies :> check.agedSynchronized; ref variesToo :> check.agedUnsynchronized; }
        in windowsTime : WindowsTimeCondition :> clock.status.quality.windowsTime
            default WindowsTimeCondition::running;
        objective { verify 'CL-009-05'; }
    }
}
