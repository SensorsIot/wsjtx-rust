package WstxTxLevel {
    private import ScalarValues::*;
    private import WstxTxPart::TransmitService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-044-12'> 'The audio drive of the station' {
        subject txControl : TransmitService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, Tx control MUST keep the audio drive of the station's
             band and play its audio at it, set by the operator in manual, and in automatic
             found with the Tune tone
             (CL-044-23) and corrected from the reading of each transmission (TxLevel,
             LevelMonitor, Transmitter).
             One step of the level is TxLevel::stepDb.
             The level that counts is the entry of the station's band (StationBand) in
             TransmitConfig::levels, taken at station start, from every TransmitSetup
             and at every StationBand.
             While the band is unknown or has no entry, the level that counted before
             stays; at station start that is levelMaxDb.
             A transmission takes the level at the start of its audio and keeps it to
             its end.
             The Tune tone follows a change of the level at once (SetScale).
             While the level is manual (TxLevelStatus::levelMode) it is the operator's:
             Tx control finds none and corrects none.
             The level is manual while TransmitSetup::managed is false or
             TxLevelStatus::alc is unavailable, and automatic otherwise.
             A level that a finding or a correction of the level gives as LevelFound for
             the station's band counts only when it has come back in a TransmitSetup; until then,
             and when it comes back with the level before, the level before counts.
             While the level is automatic a reading of a transmission (CL-044-14) moves it
             by one step at most; while it is manual it does not move.
             A reading of a transmission that arrives while the level is found corrects
             nothing.
             While the station's band is unknown a reading corrects nothing.
             The level goes down, and not below TxLevel::levelMinDb, when the ALC is
             above alcLimitPct or the output power is above the band's output power
             (TransmitSetup::powerPct).
             The level goes up, and not above TxLevel::levelMaxDb, when the ALC is 0,
             the output power is below stepUpBelowPct percent of the band's output
             power (TransmitSetup::powerPct), and the level above is below the
             ceiling of the station's band.
             A ceiling belongs to one band: a level of the station's band that the reading
             directly after the one that raised it lowers, both readings made on that band, is
             that band's ceiling, and its level does not go up to it again. Each band has at
             most one ceiling; a ceiling caps no other band, and a change of the station's
             band does not end it.
             A band's ceiling ends when a level a finding found for that band comes back as
             saved, when a TransmitSetup gives another output power (TransmitSetup::powerPct)
             while that band is the station's band than the one it was made under, and at a
             station start.
             The changed level is given as LevelFound for the station's band.
             The TransmitSetup that gives back the LevelFound of a correction of the level leaves
             TxLevelStatus::result and the ceilings as they are.
             A TransmitSetup that answers no LevelFound and changes the entry of the
             station's band in TransmitConfig::levels gives a level the operator has set: it
             makes TxLevelStatus::result absent.
             Tx control gives TxLevelStatus to the supervisor at station start and with
             every change. */
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume 'CL-044-14' {
            in :>> txControl = txControl; in :>> backend = backend; }
        require WstxStationAuthority::'CL-005-14' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def TxLevel {
        doc /* The audio drive: the gain of the station's audio in whole dB, from
             levelMinDb to levelMaxDb. */
        attribute levelMinDb : Integer = -40 { doc /* The lowest audio drive. */ }
        attribute levelMaxDb : Integer = 0 { doc /* The highest audio drive. */ }
        attribute stepDb : Integer = 1 { doc /* One step of the level. */ }
        attribute playbackScale : Real = 0.5 {
            doc /* The scale of a TransmissionAudio (PlayTransmissionAudio::scale) at the level 0
                 dB, for a waveform with a peak of 1. */ }
        attribute tuneReadMs : Integer = 1000 {
            doc /* The time between two readings of the meters of the tone of a SetTune
                 (CL-044-21). */ }
        attribute meterReadMaxMs : Integer = 400 {
            doc /* The time radio control has for one reading of the meters; Tx control
                 gives it as ReadMeters::withinMs. */ }
    }

    verification <'TC-044-013'> 'The audio drive in a transmission and a tone' {
        subject txControl : TransmitService;
        @CaseLevel { level = 1; }
        enum def Band {
            enum withEntry; enum withoutEntry;
            enum unknown { doc /* Needs reading alcAboveLimit. */ }
        }
        enum def LevelBack {
            enum saved;
            enum before {
                doc /* The TransmitSetup that answers the LevelFound of the level's correction
                     carries the level before. Needs reading alcAboveLimit. */ }
        }
        enum def LevelChangeAt {
            enum idle; enum duringTransmission; enum duringTone;
            enum afterFinding {
                doc /* The operator's level comes after a finding ended with a result. */ }
        }
        enum def CeilingEnd {
            enum none;
            enum outputPower {
                doc /* Another TransmitSetup::powerPct. Needs reading raiseThenAboveLimit. */ }
            enum levelSaved {
                doc /* A level a finding found comes back as saved. Needs reading
                     raiseThenAboveLimit. */ }
            enum otherBand {
                doc /* The station's band changes to another band and back: the ceiling caps
                     nothing on the other band and applies again on its own. Needs reading
                     raiseThenAboveLimit. */ }
        }
        enum def Reading {
            enum within; enum alcAboveLimit; enum alcZeroPoLow; enum raiseThenAboveLimit;
            enum alcAbsent;
            enum whileFinding {
                doc /* Needs a Halt that ends the transmission before its reading comes,
                     and a FindLevel admitted then. */ }
        }
        in band : Band default Band::withEntry {
            ref varies :> txControl.operations.stationBand;
            ref variesToo :> txControl.operations.transmitSetup.config.levels; }
        in levelChangeAt : LevelChangeAt default LevelChangeAt::idle {
            ref varies :> txControl.operations.transmitSetup;
            ref variesToo :> txControl.operations.stationBand; }
        in reading : Reading default Reading::within {
            ref varies :> txControl.control.meters; }
        in managed : Boolean :> txControl.operations.transmitSetup.managed default true {
            doc /* false needs reading alcAboveLimit. */ }
        in powerGiven : Boolean default true {
            doc /* false needs reading alcZeroPoLow. */
            ref varies :> txControl.operations.transmitSetup.powerPct; }
        in ceilingEnd : CeilingEnd default CeilingEnd::none {
            ref varies :> txControl.operations.transmitSetup.powerPct;
            ref variesToo :> txControl.operations.transmitSetup.levelFound;
            ref variesAlso :> txControl.operations.stationBand; }
        in levelBack : LevelBack default LevelBack::saved {
            ref varies :> txControl.operations.transmitSetup; }
        assert constraint ceilingNeedsCorrection {
            ceilingEnd == CeilingEnd::none or (managed and powerGiven and band != Band::unknown) }
        assert constraint findingNeedsAutomatic {
            levelChangeAt != LevelChangeAt::afterFinding or (managed and band != Band::unknown) }
        assert constraint readingWhileFindingNeedsAutomatic {
            reading != Reading::whileFinding or (managed and band != Band::unknown) }
        objective { verify 'CL-044-12'; }
    }

    requirement <'CL-044-23'> 'The level found with the Tune tone' {
        subject txControl : TransmitService;
        in ref backend : WstxShack::Backend;
        doc /* Tx control MUST, on every FindLevel it admits, find the audio drive of the
             station's band with the Tune tone (CL-111-06) and radio control's meters, give
             it as LevelFound to be saved as the band's level in the profile (CL-005-14), and
             tell how the finding ended (LevelFinding, Transmitter).
             A FindLevel is refused with the first of these that applies, in this order, and
             the order counts: transmitUnsupported while the transmitter is off; notReady
             while it is notReady; busy while it is not idle; notAutomatic while the level
             is manual (CL-044-12); bandUnknown while the station's band is unknown.
             transmitUnsupported and notReady cannot both apply, since the transmitter is in
             one state at a time. Every other two neighbouring checks can both apply, and the
             first decides.
             A FindLevel is answered at once: as accepted when it is admitted, and as not
             accepted with its refusal otherwise; a refused one changes nothing.
             An admitted FindLevel starts the Tune tone of CL-111-06 and finds the level of
             the station's band with it: the tone that FindLevel starts, from its check to
             the end of the finding, is the finding's tone, and the finding's ReadMeters and
             their answers belong to it.
             The tone of a finding starts at startDb.
             The tone of a finding goes out at TuneTone::toneHz, played at its played
             frequency (WstxTransmitState::'CL-009-07').
             settleMs after the output reports the tone of a finding playing (PlayTaken,
             the answer to the PlayTransmissionAudio of that tone), and settleMs after each
             answer to the finding's last reading, Tx control asks radio control for the meters
             and decides by the first of the five rules below that applies, in their order, and
             the order counts.
             Without an ALC value the finding ends with noALC. A reading that also has an
             SWR of swrFaultX10 or more is an SWR fault all the same (CL-044-14).
             With an SWR of swrFaultX10 or more the finding ends with highSWR, and the
             reading is an SWR fault (CL-044-14).
             With an ALC above 0, or an output power above the band's output power, the
             level one step below the present one, and not below levelMinDb, is found, for
             the result saved.
             At the level levelMaxDb that level is found, for the result maxWithoutALC.
             Otherwise the level goes one step up and the tone follows.
             Every two neighbouring rules of the first four can both apply, and the first
             decides; the fifth applies only where none of them applies.
             A reading that radio control refuses (MeterReadingRefused) or that fails
             (MetersFailed) ends the finding with metersNotRead.
             An end of its tone that the finding did not make ends it with interrupted: a
             check that does not end with radio control ready, the station set up without
             inputFault and the output ready; radio control, the output or the setup lost; the
             TransmissionAudio refused by the output; Halt; a SetTune that switches off; the
             tone's limit; the end of the StationRun.

             A finding that ends with metersNotRead or interrupted finds no level.
             A StationBand that changes the band, or makes it unknown, while the level is
             found ends the finding with interrupted; during its check the finding ends at the
             CheckDone, and the radio is not keyed for it.
             A finding ends its tone when it ends.
             The level found is given as LevelFound for the station's band; Tx control waits
             for the answering TransmitSetup without a limit, and until it comes the
             result is absent. The answering TransmitSetup gives the result: saved or
             maxWithoutALC, by the rules above, when it carries the level found, and
             storageUnavailable when it carries the level before. A TransmitSetup that answers
             the LevelFound of an earlier finding while a later finding runs gives that level
             (CL-044-12) and leaves the result absent.
             While the level is found, TxLevelStatus::finding is true.
             TxLevelStatus::result is that of the last finding of the StationRun, whatever
             band it was found on; a change of the station's band leaves it as it is.
             The finding asks radio control to set nothing on the radio. */
        require WstxTransmitState::'CL-111-06' {
            in :>> txControl = txControl; in :>> backend = backend; }
        require WstxCatControl::'CL-008-17' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        require WstxStationAuthority::'CL-005-14' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        assume WstxPlayback::'CL-009-06' {
            in :>> output = backend.audio.output; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def LevelFinding {
        doc /* The values of finding the level with the Tune tone, and of a tone under an
             SWR fault (CL-044-21). */
        attribute startDb : Integer = -30 {
            doc /* The level at which the tone of a finding starts; a tone under an SWR
                 fault starts at it, or at the band's level when that is lower
                 (CL-044-21). */ }
        attribute settleMs : Integer = 400 {
            doc /* The wait before each reading of a finding, and before each next reading
                 of a tone that steps up under an SWR fault (CL-044-23, CL-044-21). */ }
        attribute swrFaultX10 : Integer = 30 {
            doc /* An SWR of this or more is a fault, as ten times the ratio. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }

    verification <'TC-044-026'> 'A level found and its result' {
        subject txControl : TransmitService;
        @CaseLevel { level = 1; }
        enum def AlcCourse {
            enum risesBelowTop; enum neverRises;
            enum absent { doc /* The reading has no ALC value: noALC. */ }
            enum swrFault { doc /* The reading has an SWR at the fault level: highSWR. */ }
            enum readingFails { doc /* MetersFailed or MeterReadingRefused: metersNotRead. */ }
        }
        enum def BandChange {
            enum none; enum duringTone; enum duringCheck;
            enum afterEnd { doc /* After the finding ended: the result stays. */ }
        }
        enum def ToneEnded {
            enum none;
            enum halt { doc /* A Halt ends the finding's tone: interrupted. */ }
        }
        enum def LevelBack {
            enum saved;
            enum before {
                doc /* The answering TransmitSetup carries the level before:
                     storageUnavailable. */ }
        }
        in alcCourse : AlcCourse default AlcCourse::risesBelowTop {
            ref varies :> txControl.control.meters; }
        in bandChange : BandChange default BandChange::none {
            ref varies :> txControl.operations.stationBand; }
        in toneEnded : ToneEnded default ToneEnded::none {
            ref varies :> txControl.operations.halt; }
        in levelBack : LevelBack default LevelBack::saved {
            ref varies :> txControl.operations.transmitSetup; }
        objective { verify 'CL-044-23'; }
    }

    verification <'TC-044-028'> 'A level found on request and saved' {
        subject backend : WstxShack::Backend;
        @CaseLevel { level = 3; }
        in saved : Boolean default true {
            doc /* The failure it shows: a level found that the profile does not save as the
                 entry of the band it was found on, or that does not come back to Tx control as
                 the level then saved in the profile, so that Tx control plays at another level or
                 gives another result (WstxStationAuthority::'CL-005-14'); or meters that
                 radio control gives in other units than MeterReadings, so that another level
                 is found (WstxCatControl::'CL-008-17'). false: the profile cannot write the
                 station config. */
            ref varies :> backend.profile.config; }
        objective { verify 'CL-044-23'; }
    }

    requirement <'CL-044-14'> 'The transmit signal watched' {
        subject txControl : TransmitService;
        in ref backend : WstxShack::Backend;
        doc /* While the station runs, Tx control MUST watch the radio's transmit signal by
             reading its meters once in every transmission, show trouble that lasts, and
             stop at an SWR fault and put no message on the air from then until a Tune tone
             runs clean (LevelMonitor, Transmitter).
             Tx control asks radio control for the meters (ReadMeters) once in each
             transmission, when half of the audio that was left at the start of the
             audio has played.
             It asks for none when less than meterMinRemainingMs was left; the readings of a
             tone are those of CL-044-21 and CL-044-23.
             The reading of a transmission does not depend on
             TransmitSetup::managed.
             The transmission, its audio and its release do not wait for the reading,
             and a reading that fails changes nothing.
             A reading counts wherever it arrives, also after the audio of its
             transmission has ended: for the correction of the level (CL-044-12), the
             warnings and the SWR fault.
             A condition of a reading that needs a value the reading does not have
             (WstxKeying::MeterReadings: alc, poPct, swrTimesTen), or that needs the band's
             output power while TransmitSetup::powerPct is absent, is not true for that
             reading: the level does not move by it, the row of readings of a warning that
             needs it ends with that reading of a transmission, and without an SWR value the
             reading is no SWR fault and ends none. This applies to every reading Tx control
             judges: of a transmission, of a tone (CL-044-21) and of a finding (CL-044-23).
             In both LevelModes a LevelWarning is shown from the reading that makes
             consecutiveReadings readings in a row with its condition, until the first
             reading without it; the row counts the readings of transmissions only, a reading
             of a tone or of a finding neither adds to it nor ends it, and it runs over the
             readings of every band and starts anew at a station start: alcHigh for an ALC of
             alcHighPct or more, poLow for an
             output power below poLowPct percent of the band's output power, swrHigh
             for an SWR of swrHighX10 or more.
             In both LevelModes an SWR of LevelFinding::swrFaultX10 or more is an SWR fault:
             it ends the transmission or the tone under way, the transmitter is notReady
             with the reason swrFault (CL-111-01), and LevelWarning::swrFault is shown,
             on every band, until a Tune tone runs clean (CL-044-21).
             An SWR fault gives no HaltReceipt and leaves TransmitStatus::haltResult as it
             is. */
        require WstxCatControl::'CL-008-17' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxTransmitState::'CL-009-03' {
            in :>> txControl = txControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def LevelMonitor {
        doc /* The values of the supervision of a transmission by the radio's meters. */
        attribute meterMinRemainingMs : Integer = 2000 {
            doc /* A transmission with less audio left at its start has no reading. */ }
        attribute alcLimitPct : Integer = 8 {
            doc /* In percent of the radio's ALC zone
                 (WstxKeying::MeterReadings::alc), as alcHighPct. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute alcHighPct : Integer = 50 {
            doc /* From this ALC on the ALC is high. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute stepUpBelowPct : Integer = 80 {
            doc /* The level goes up only below this share of the band's output
                 power. */ }
        attribute poLowPct : Integer = 50 {
            doc /* Below this share of the band's output power the output is low. */ }
        attribute swrHighX10 : Integer = 20 {
            doc /* From this SWR on the SWR is high, as ten times the ratio. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute consecutiveReadings : Integer = 3 {
            doc /* A warning is shown from this many readings in a row. */ }
    }

    verification <'TC-044-017'> 'The meters read in a transmission' {
        subject txControl : TransmitService;
        @CaseLevel { level = 1; }
        enum def Reading {
            enum within; enum alcHigh; enum poLow; enum swrHigh; enum swrFault;
            enum swrAbsent { doc /* Needs readings of swrHigh before it. */ }
            enum failed { doc /* MetersFailed or MeterReadingRefused. */ }
        }
        enum def Start { enum onTime; enum tooLate; }
        enum def ReadingAt {
            enum ownAudio;
            enum afterEnd {
                doc /* Its transmission was ended by a Halt before it comes. Needs
                     reading swrFault. */ }
            enum laterTransmission {
                doc /* It comes while the next transmission is keyed or plays. Needs reading
                     swrFault. */ }
            enum duringTone {
                doc /* It comes while a Tune tone plays. Needs reading swrFault. */ }
        }
        enum def Between {
            enum none;
            enum tone {
                doc /* A Tune tone whose readings lack the condition comes between two
                     readings of the row. Needs reading alcHigh. */ }
            enum bandChange {
                doc /* The station's band changes between two readings of the row, or after
                     an SWR fault. Needs reading alcHigh or swrFault. */ }
        }
        in reading : Reading default Reading::within {
            ref varies :> txControl.control.meters; }
        in startTime : Start default Start::onTime {
            ref varies :> txControl.qso.request.periodStartUTCMs; }
        in powerGiven : Boolean default true {
            doc /* false needs reading poLow. */
            ref varies :> txControl.operations.transmitSetup.powerPct; }
        in readingAt : ReadingAt default ReadingAt::ownAudio {
            ref varies :> txControl.control.meters; ref variesToo :> txControl.operations.halt; }
        in between : Between default Between::none {
            ref varies :> txControl.qso.tune; ref variesToo :> txControl.operations.stationBand; }
        objective { verify 'CL-044-14'; }
    }

    requirement <'CL-044-21'> 'A fault of the transmitter corrected by a tune' {
        subject txControl : TransmitService;
        in ref backend : WstxShack::Backend;
        doc /* Tx control MUST let the operator check the radio's transmit signal with the Tune
             tone and clear an SWR fault with it: a tune that runs clean clears it; a tune
             ends at once at a fault-level SWR (Transmitter, LevelFinding, TxLevel).
             While the tone of a SetTune is on (CL-111-06), Tx control asks radio control for
             the meters when the output reports that tone playing (PlayTaken, the answer
             to the PlayTransmissionAudio of that tone) and then every TxLevel::tuneReadMs,
             whatever the LevelMode and TransmitSetup::managed; it shows them as
             TxLevelStatus::meters and TxLevelStatus::alc.
             A reading that falls due while one is open is asked when that one is answered;
             while the level steps up under an SWR fault, the next reading is asked
             LevelFinding::settleMs after the answer to the last.
             A reading of the tone with an SWR of LevelFinding::swrFaultX10 or more is an SWR
             fault (CL-044-14).
             While an SWR fault lasts, the tone starts at the lower of LevelFinding::startDb
             and the level of the station's band (CL-044-12), and goes one step up after
             each reading with an SWR value below swrFaultX10, until it has reached the
             level of the band.
             At the level of the band, the first reading with an SWR value below
             swrFaultX10 ends the SWR fault (NotReadyReason::swrFault and
             LevelWarning::swrFault); the tone goes on.
             While an SWR fault lasts, a reading that radio control refuses
             (MeterReadingRefused) or that fails (MetersFailed) ends the tone; at other times
             it changes nothing but TxLevelStatus::radioFailure. */
        require WstxCatControl::'CL-008-17' {
            in :>> radioControl = backend.radioControl; in :>> backend = backend; }
        assume WstxPlayback::'CL-009-06' {
            in :>> output = backend.audio.output; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    verification <'TC-044-029'> 'A tune under an SWR fault' {
        subject txControl : TransmitService;
        @CaseLevel { level = 1; }
        enum def Course {
            enum clean { doc /* Every reading of the tone has an SWR below the fault level. */ }
            enum faultAgain {
                doc /* A reading of the tone has an SWR at the fault level. Needs fault. */ }
            enum readingFails {
                doc /* A reading of the tone fails or is refused: only
                     TxLevelStatus::radioFailure changes. */ }
            enum readingFailsUnderFault {
                doc /* A reading of the tone fails or is refused while the SWR fault lasts:
                     the tone ends. Needs fault. */ }
        }
        enum def DueWhileOpen { enum notDue; enum due; }
        enum def BandLevel {
            enum aboveStart;
            enum belowStart {
                doc /* The level of the station's band is below LevelFinding::startDb: the tone
                     starts at it. Needs fault. */ }
        }
        in fault : Boolean default false {
            doc /* true: an SWR fault is present when the SetTune is admitted. */
            ref varies :> txControl.control.meters; }
        in course : Course default Course::clean { ref varies :> txControl.control.meters; }
        assert constraint underFault {
            fault or (course != Course::faultAgain and course != Course::readingFailsUnderFault) }
        in bandLevel : BandLevel default BandLevel::aboveStart {
            ref varies :> txControl.operations.transmitSetup.config.levels; }
        assert constraint belowStartUnderFault { fault or bandLevel != BandLevel::belowStart }
        in dueWhileOpen : DueWhileOpen default DueWhileOpen::notDue {
            doc /* due: a reading falls due while the one before is not answered. */
            ref varies :> txControl.control.meters; }
        objective { verify 'CL-044-21'; }
    }
}
