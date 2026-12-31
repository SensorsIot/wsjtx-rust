package WsjtRustRadioControllerRequirements {
    doc /* The rules of the radio controller, its slice twins and its transmitter twin, and their
           test cases. */
    private import WstxMarks::*;
    private import WsjtRustRadioController::RadioController;

    requirement <'CL-008-04'> 'The radio link and the shack\'s slices kept' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* In service the radio controller MUST search at startup and when the radio settings
             change, except when it saves its own discovery. With a named or discovered radio it
             keeps retrying a lost link with increasing waits, subject to the session faults in
             'CL-013-01'. The controller reports the delay as retryAfterMs.
             A CAT link needs a dial answer, a FlexRadio link a successful setup. At shutdown
             the controller stops reconnecting and signals linkClosed when closing finishes.
             CAT serves station A. On a FlexRadio the controller requests up to the configured
             slice count within the radio's capacity, attaches slices by letter and reserves a
             lost slice's place until the operator answers. A yes permits another opening and a
             no asks settings for one fewer slice.
             A slice becomes live at the end of the first CAT poll, at successful FlexRadio setup
             or after tuning a later slice. Loss of the link alone can leave it live, even
             through reconnection. Closing or losing the slice, a close that does not finish, or
             a change of radio settings takes it out of service. */
        require 'CL-008-05' { in :>> radioController = radioController; }
        require 'CL-008-09' { in :>> transmitterTwin = radioController.transmitterTwin; }
        require 'CL-044-15' { in :>> radioController = radioController; }
        require 'CL-008-17' { in :>> transmitterTwin = radioController.transmitterTwin; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-044-15'> 'The radio found' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* The radio controller MUST give settings the Hamlib rig list and the ShackUI the
             search result, any model or kind mismatch, and the slice capacity of the found
             radio, else the named one, else one, limited to six stations. It asks settings to
             name a discovery only if no radio was named. Without either it reports noRadio and
             waits for a choice.
             CAT discovery needs a named serial model and a dial answer. It asks settings to keep
             changes to the answering port, its identity and rate. The rates shared with settings
             are 115200, 57600, 38400, 19200, 9600, 4800, 2400 and 1200 baud.
             While the controller searches for a radio through CAT or waits to try again, and the
             kept port is present, a radio that answers at its kept port and rate (catPlace) is
             found within about 20 seconds from when it answers CAT, or from the start of the
             search if it answered before, at whatever point that happens and however many serial
             ports the PC has. This holds where Hamlib gives the radio's model at most 1 second
             for an answer and the radio gives each answer within half of that. Any other radio
             at its kept port and rate is found at the latest by the first retry after the search
             ('CL-008-04').
             A radio at another port, or at another rate of its model, is found by the search
             too. A radio whose serial port was not there when the search before began, or comes
             during a search, is found without waiting for the rest of the search, also where
             that port failed before it went. The promise for the kept port and rate holds
             meanwhile. A failed search during a retry leaves the earlier result in place.
             The radio's abilities and ranges come from its last report or the answering CAT
             model. An absent receive range or empty transmit list imposes no restriction of its
             own. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-008-05'> 'Only what the radio answered' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* The twins MUST distinguish desired values from radio reports. A lost link can
             leave old readings visible until the next link clears the reports of dial, mode,
             split, VOX, power, PTT, attenuator and preamp. The temporary dial of a split
             operation is excluded as described in 'CL-008-13'. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-044-09'> 'A value changed only where it differs, confirmed by its readback' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* For an ordinary CAT setting the controller MUST leave a matching value alone and
             confirm a change by readback, or by acceptance if the value is unreadable. It checks
             mode and dial together after a change where both can be read. A refused or
             unsupported passband width permits a mode request without a width, and neither the
             width nor the second VFO's mode has a readback. */
        require 'CL-008-05' { in :>> radioController = radioController; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-012'> 'A value changed only where it differs, by its readback' {
        subject radioController : WsjtRustRadioController::RadioController;
        objective { verify 'CL-044-09'; }
    }

    requirement <'CL-044-10'> 'The values the twins keep on the radio' {
        subject radioController : WsjtRustRadioController::RadioController;
        doc /* The twins MUST restore the station's desired dial and USB data mode, and on CAT
             the requested split state, VOX off and the transmitter band's power, when the radio
             can be set and is free. Unavailable optional settings are skipped, but a required
             dial or CAT split on cannot be skipped. The twins retain their targets through link
             loss.
             A refused correction or persistent mismatch raises valueNotSetBack for the slice or
             transmitter and blocks ordinary corrections for that owner. Losing the link during
             correction is distinct from a confirmed difference. */
        require 'CL-044-09' { in :>> radioController = radioController; }
        require 'CL-008-05' { in :>> radioController = radioController; }
        require 'CL-008-04' { in :>> radioController = radioController; }
        require 'CL-008-09' { in :>> transmitterTwin = radioController.transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-008-09'> 'Keying and releasing the transmitter' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* PTT MUST be on only while a tone is generated, and for the times the radio needs to
             key before it and to release after it.
             The transmitter twin keys for a current approval on its station's slice after
             the first poll and any required shift, and release when the approval ends. It uses
             the data input where PTT distinguishes the inputs. It confirms each switch by the
             radio's PTT report, or by acceptance if PTT cannot be read or the link is closing.
             With keyOverLink the twin releases an unexpected transmission, also on reconnection,
             and retries an unconfirmed release while the link permits. Without that ability it
             sends neither command. While the radio may be keyed, normal polling and setting wait
             for release, but meter reads and switch confirmation may proceed.
             A halt cancels the approval and any Tune check, requests release where possible and
             blocks each existing station until its own ReleaseTransmitter with atHalt. A pending
             key is dropped if its approval ends, and a key already sent then needs release
             instead of further confirmation. A release from another station cannot cancel the
             holder's approval.
             Before closing a link the twin attempts any release still owed if the link permits
             it. A failed key or release raises keyNotConfirmed, except for an interrupted switch
             at close and the final release at shutdown. If release cannot reach the radio it may
             remain keyed until a later link or its own timer releases it. */
        require 'CL-008-13' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-007'> 'Keying and releasing' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-008-09'; }
    }

    requirement <'CL-008-17'> 'The meters read while the radio may be keyed' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST request meters only while the radio may be keyed. ALC
             and power are rounded percentages and SWR is rounded in tenths. A refused meter is
             absent, whereas a failed reading sets meterReadFailed and leaves the last meters
             available. */
        require 'CL-008-09' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-008-13'> 'The split around the key' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* For a known dial the transmitter twin MUST confirm the shifted frequency before
             keying, on the second VFO for rig or on the main dial for fakeIt. Acceptance
             suffices for an unreadable frequency. A failed shift blocks the key and a required
             second VFO mode must be accepted.
             During fakeIt the slice reports its unshifted dial. After cancellation or confirmed
             release the twin restores the desired dial, or the saved dial if none is desired,
             before another key. On an orderly close it attempts restoration without readback if
             release permits, and after link loss the next link applies the desired dial where
             possible. */
        require 'CL-009-07' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-017'> 'The shift confirmed before the key' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-008-13'; }
    }

    requirement <'CL-009-09'> 'The radio ready to transmit' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST report the applicable radioNotReady reasons and refuse
             new messages while any applies or the station lacks an attached, fault-free slice.
             The ShackUI gets the reasons together with any retry delay from 'CL-008-04'.
             The same conditions revoke approval except that missing CAT input alone allows an
             approved transmission or tone to continue. A slice's valueNotSetBack blocks that
             station, whereas a transmitter fault blocks all stations.
             An uncorrectable difference reports radioDiffers to the shack, and a failed switch
             or unrecoverable link error reports radioError. Ordinary link loss alone causes
             neither. A Tune check can clear faults, a new link after a radio settings change
             clears older value and link faults, and selecting a working endpoint or clearing its
             selection can clear that audio error.
             Only the release confirmed by a Tune check clears keyNotConfirmed, even after a
             radio change. */
        require 'CL-008-04' { in :>> radioController = transmitterTwin.that as RadioController; }
        require 'CL-008-09' { in :>> transmitterTwin = transmitterTwin; }
        require 'CL-044-10' { in :>> radioController = transmitterTwin.that as RadioController; }
        require 'CL-009-11' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-010'> 'The radio ready to transmit or not' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-009-09'; }
    }

    requirement <'CL-009-11'> 'The Tune check' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* A Tune check can bring a retry forward. Before approving Tune or level finding the
             transmitter twin MUST check the link, ability to key, attachment, release and kept
             values. CAT also requires the first poll to finish and both audio endpoints to open,
             with input still open at approval. A failed release during the first poll fails the
             pending check.
             Successful checks of the link, release and settings clear their respective faults
             independently. A failed check refuses the request with radioNotReady, and a halt or
             the requesting station's release cancels the check. The check itself neither keys
             nor clears an SWR fault. */
        require 'CL-008-04' { in :>> radioController = transmitterTwin.that as RadioController; }
        require 'CL-008-09' { in :>> transmitterTwin = transmitterTwin; }
        require 'CL-044-10' { in :>> radioController = transmitterTwin.that as RadioController; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-022'> 'A Tune check in the first poll of a new link' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-009-11'; }
    }

    requirement <'CL-009-12'> 'Keying a FlexRadio' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST use the reported ability to key for a FlexRadio as for
             CAT. Without keyOverLink it reports cannotKey on a connected radio and refuses Tune
             and transmission. */
        @NotStated { what = "FlexRadio transmission depends on 'CL-013-09'."; }
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-009-06'> 'The audio of a transmission played' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST play only the approved station's audio after key
             confirmation, at the applicable drive and within full scale. It plays a transmission as
             one unbroken sound at one audio drive: the drive that counts when its audio starts
             holds from its first sample played to its last. This depends neither on what else the
             radio controller does meanwhile nor on the load of the PC.
             The twin gives AudioStarted when it begins writing signal frames. A tone starts at its
             beginning, while a waveform skips both skipSamples and the samples elapsed waiting for
             the key, with no start if none remain; the samples it plays stay at their time. A
             transmission that starts later than its first sample, for either reason, rises from
             nothing as softly as one that starts with it.
             Only a Tune tone and the tone of a level finding follow a change of their level while
             they sound. HaltAudio, withdrawn approval or loss or change of output discards at once
             all audio that has not sounded. */
        require 'CL-009-15' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-028'>
    'A transmission sounds whole while the radio controller is held up'
    {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-009-06'; }
    }

    verification <'TC-009-030'>
    'A late transmission rises softly and keeps its samples at their time'
    {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-009-06'; }
    }

    requirement <'CL-009-18'> 'Each break in the sound of a transmission given for the journal' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* When the sound of a transmission breaks all the same ('CL-009-06'), the transmitter
             twin MUST give the shack (journalPort) one AudioBreak for each break, as soon as it
             knows of it, with the station whose transmission it was and the AudioBreakKind, so
             that the operator sees what disturbs his signal: with inProgram his PC or the program,
             with reportedByWindows the way between Windows and his radio. An InputBreak of the
             currentSlice ('CL-009-19') while a transmission sounds counts as such a break of it.
             An end by a halt, a withdrawn approval, or a lost or changed output is no break, and a
             tone gives none. */
        require 'CL-009-19' { in :>> sliceTwin = transmitterTwin.currentSlice; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-19'> 'Each break Windows reports in the radio\'s sound passed on' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* The slice twin MUST give the transmitter twin (inputBreakPort) one InputBreak for
             each break Windows reports in the sound its slice receives, as soon as it knows of it,
             and none for a break the program itself caused. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-17'> 'One station at a time on the transmitter' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST serve one station at a time. The last station approved
             for a message retains priority while it needs the transmitter for a QSO, including
             while listening. Other stations waiting to send keep their places in order of first
             refusal until approval or the end of their need. Tune and level finding do not join
             that queue.
             A repeated request from the holder or the station under check has no answer. A
             competing station gets otherStationTransmits before any readiness refusal, then
             radioNotReady takes precedence over swrFaultLasts for messages. An approval carries
             the shift and lasts until the station releases it or the twin withdraws it. */
        require 'CL-009-09' { in :>> transmitterTwin = transmitterTwin; }
        require 'CL-009-11' { in :>> transmitterTwin = transmitterTwin; }
        require 'CL-044-23' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-07'> 'The shift of a split operation' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST give Transmit the shift to subtract from the requested
             Tx offset. The shift is zero without split and otherwise places the tone in the
             radio's audio passband. The shift stays fixed for the approval. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-044-12'> 'The audio drive of the station' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST share drive and output power by band across stations.
             Settings keep the common and per-band drives and explicitly entered powers across
             runs. A band without a drive takes the common drive. A band without an entered power
             defaults to 100 percent.
             SetTxPower accepts whole percentages in the BandPower range. Other entries have no
             effect. An edit updates the target at once, but the current transmission keeps its
             power for the radio and for the meter comparisons until release. The ShackUI gets powers
             for working bands, station bands and bands with entries.
             Drive starts in automatic mode. The last successful meter reading selects manual
             mode if ALC is absent and automatic mode otherwise. Only manual mode accepts
             SetAudioDrive within the AudioDrive range. 'CL-009-06' says when a drive counts for a
             transmission.
             With rememberTuneLevel on, settings also keep Tune levels by band and a change for
             the tuned band affects its tone. Without an entry the tone starts from the band's
             drive, subject to 'CL-044-21'. With the option off a change during a tone affects
             the tone alone.
             In automatic mode the transmitter twin corrects the drive of the band once after the
             audio of each transmission, by what the meters showed in it, down or up, towards the
             power target within the drive range. The ALC limit has priority over more power, and a
             raise is limited so that a power meter that reads too low cannot drive the radio far
             beyond the ALC limit. */
        require 'CL-044-14' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-038'>
    'Each transmission unbroken at one level, and the ALC brought within its limit after a few'
    {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-044-12'; verify 'CL-009-06'; }
    }

    verification <'TC-044-034'>
    'An output power changed during a transmission counts from the next one'
    {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-044-12'; }
    }

    verification <'TC-044-031'> 'The LevelMode follows the ALC of the last reading' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-044-12'; }
    }

    requirement <'CL-044-23'> 'The audio drive found with the Tune tone' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST find drive with a Tune tone only in automatic LevelMode
             on a known band. After the usual transmitter checks the refusals are notAutomatic
             and bandUnknown. An eligible finding starts with its check and reports interrupted
             if that check fails. When the meters end the finding, the station gets findingEnded
             or, for an SWR fault, swrFaultLasts.
             The twin applies the drive it found for levelSet, backs off when ALC limits power
             (alcBeforeTarget) and uses the maximum for maxWithoutALC. At very low power the
             finding uses ALC alone and cannot give alcBeforeTarget. Missing ALC, an SWR fault, a
             failed reading or interruption leaves the drive unchanged, with noALC taking
             precedence over highSWR in the result.
             The ShackUI gets the last result across bands until another finding starts or a
             manual drive change is accepted. The powerNotReached warning accompanies
             alcBeforeTarget. */
        require 'CL-044-12' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-028'> 'An audio drive found on request and set' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-044-23'; }
    }

    verification <'TC-044-035'>
        'A level finding at a very low output power ends without powerNotReached' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-044-12'; verify 'CL-044-23'; }
    }

    requirement <'CL-044-14'> 'The transmit signal watched' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST monitor transmissions and tones in both drive modes. For
             an SWR fault it withdraws approval with swrFaultLasts, reports swrFault to the shack
             and blocks messages on every band until a clean Tune ('CL-044-21'). A delivered
             reading can reveal a fault after the message ends, and a missing SWR value neither
             sets nor clears one.
             The ShackUI gets persistent high ALC and SWR warnings based on the last usable
             readings of successive transmissions across bands. Tones and transmissions without a
             usable reading do not count. Low power can warn immediately when the drive cannot
             rise. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-033'>
    'A low reading at a very low output power: no audio drive raised at the ALC limit, no poLow'
    {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-044-12'; verify 'CL-044-14'; }
    }

    requirement <'CL-044-21'> 'A fault of the transmitter corrected by a tune' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST allow a checked Tune under an SWR fault and clear the
             fault only on a clean SWR reading at the requested Tune level. The recovery tone
             starts no higher than the requested level and steps up only after clean SWR
             readings. A missing SWR value cannot advance recovery and level finding cannot clear
             the fault. Fault-level SWR stops the tone, and a failed meter read stops a recovery
             tone even though an ordinary Tune can continue. */
        require 'CL-044-14' { in :>> transmitterTwin = transmitterTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-029'> 'A tune under an SWR fault' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-044-21'; }
    }

    requirement <'CL-008-11'> 'The station\'s band chosen and held' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* The slice twin MUST give the station its band and offer the controls its
             frequencies, marking the desired offer.
             The usual frequency of a band for the station's OperatingMode is the working
             frequency WSJT-X's default list marks preferred, without it the first one the
             operator added or altered, which is one not in that list, otherwise none. It is never
             a DXpedition frequency, one that list names so.
             Each band with a usual frequency is offered once at it. Beside these stand the
             operator's other added or altered frequencies and, only while the station's
             activityInForce is hound, the DXpedition frequencies. Nothing outside the known
             radio ranges is offered, and all of these while no ranges are known.
             At startup it takes the recorded band or 20m, falling back to the first band with a
             usual frequency or none. Only the band persists across starts.
             ChooseBand, also while disconnected, selects the band's usual frequency or the dial
             frequency it names. That is a working frequency of the station's OperatingMode, or any
             other for which the dial and everything the station can send there, at every Tx offset
             of txOffsetRange in FT8 and in FT4, lie inside one amateur band, by the band limits
             that hold for a WorkingFrequency. The band follows from the dial frequency named, and
             a band named beside it must be that band. The choice adds neither a working frequency
             nor a BandOffer. A choice refused with a BandRefusal changes neither the band nor the
             desired dial.
             A mode change uses the band's usual frequency if it has one, else keeps the desired
             dial. A change of the offers, as on leaving the Hound, changes by itself neither the
             station's band nor its desired dial. Turning the radio dial changes neither band nor
             target. */
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-005-15'> 'The radio given the wanted dial' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* At startup and after a radio settings change the slice twin MUST apply the
             station's desired dial before a newly attached slice becomes live, without keying. A
             desired dial that is still a working frequency of the station's band and
             OperatingMode survives a radio change, otherwise the band's usual frequency applies
             or, if it has none, the desired dial stays. A missing target leaves the radio dial
             alone. A CAT correction fault can leave the slice live but unable to transmit, and a
             slice that stayed live through link loss need not become live again. */
        require 'CL-008-11' { in :>> sliceTwin = sliceTwin; }
        require 'CL-044-10' { in :>> radioController = sliceTwin.that as RadioController; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-005-013'> 'The wanted dial given to the radio' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        objective { verify 'CL-005-15'; }
    }

    requirement <'CL-008-22'> 'The attenuator and the preamp as the radio has them' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* The slice twin MUST report the attenuator and the preamp as the radio has them,
             within about five seconds while the radio receives. It keeps no desired value for
             either and never switches the preamp.
             A value is absent where the radio does not offer it or has not told it since the
             last link began. A missing, refused or unintelligible answer to this question is no
             fault; for the link 'CL-008-06' holds. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-008-23'> 'The attenuator switched by the operator' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* The slice twin MUST switch the attenuator only at the operator's request
             (SetAttenuator), also while Auto is on and during a QSO.
             While the radio transmits, the request waits until the transmission has ended, and
             then it is carried out. The latest request takes the place of one that waits. A key
             goes out before a request that waits. A request ends with the link: it is never
             carried out on a later link.
             A request not carried out gives its reason (attenuatorRefusal). A command that the
             radio refuses, cannot carry out, leaves unanswered or does not confirm raises by
             itself no valueNotSetBack, no radioNotReady and no halt. */
        require 'CL-008-22' { in :>> sliceTwin = sliceTwin; }
        require 'CL-044-09' { in :>> radioController = sliceTwin.that as RadioController; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-008-012'>
    'The attenuator and preamp follow the radio, and no missing answer or untaken request costs the link'
    {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        objective {
            verify 'CL-008-22';
            verify 'CL-008-23';
            verify 'CL-008-06' {
                subject :>> link = (((sliceTwin.that as RadioController).that
                    as WsjtRustShack::Shack).that as WsjtRustShack::ShackEnvironment).cat; }
        }
    }

    requirement <'CL-008-14'> 'The input AudioEndpoint opened' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        doc /* For CAT, receiveAudio MUST use the named input AudioEndpoint by id and deliver its
             buffers as AudioPackets. It accepts one or two channels at 44100 or 48000 Hz in a
             SoundDevice encoding. An unsupported format is refused, and an open input without
             buffers can remain open. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-002-002'> 'An input AudioEndpoint opened by its id' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        objective { verify 'CL-008-14'; }
    }

    requirement <'CL-008-08'> 'The slice audio kept coming' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        doc /* The receiveAudio connection MUST supply the slice twin from the named CAT input or
             its FlexRadio stream. The twin reports the input condition to the station controls.
             A missing CAT input is retried automatically, and selecting another input discards
             the old stream. A refused format raises linkError and waits for a Tune check,
             endpoint selection or radio settings change. */
        require 'CL-008-14' { in :>> link = link; }
        require 'CL-013-06' { in :>> link = link; }
        @BuildStatus { build = BuildProgress::partlyBuilt; }
    }

    requirement <'CL-013-06'> 'The DAX receive stream given to the slice twin' {
        subject link : WsjtRustRadioController::SliceAudioLink;
        doc /* On a FlexRadio, receiveAudio MUST deliver the session's DAX receive stream as
             timed AudioPackets with detectable losses marked. The DAX stream carries two
             channels of 32-bit floating point samples at 24 kHz. A missing channel gives no
             audio, and a new session cannot continue an old stream as if no loss occurred. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-009-08'> 'The output AudioEndpoint opened' {
        subject link : WsjtRustRadioController::TransmitterAudioLink;
        doc /* For CAT, transmitAudio MUST use the named output AudioEndpoint by id and deliver
             frames in order at 48000 Hz on one or two channels in a SoundDevice encoding. An
             unsupported format is refused. An opening that times out or an output that stalls
             during playback counts as missing. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-008-006'> 'An output AudioEndpoint opened by its id' {
        subject link : WsjtRustRadioController::TransmitterAudioLink;
        objective { verify 'CL-009-08'; }
    }

    requirement <'CL-009-14'> 'The output AudioEndpoint kept open' {
        subject link : WsjtRustRadioController::TransmitterAudioLink;
        doc /* While in service on CAT, transmitAudio MUST keep the selected output open and
             retry a missing output automatically. An absent or missing output prevents
             transmission. A refused format raises linkError and waits for a Tune check, endpoint
             selection or radio settings change. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-013-01'> 'The session with a FlexRadio' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* For a FlexRadio the cat connection MUST share one control session and its DAX
             streams across the shack. Session loss permits reconnection, except that
             incompatibleAPI and protocolError raise linkError and suspend automatic attempts
             until a Tune check or radio settings change. */
        require 'CL-013-02' { in :>> link = link; }
        require 'CL-013-04' { in :>> link = link; }
        require 'CL-013-05' { in :>> link = link; }
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-013-05'> 'Receive only' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* Discovery MUST be passive. The receive session may send a registration datagram
             but cannot key the radio. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-013-02'> 'A session set up from the settings' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* The session MUST use the configured radio address or discover a single radio by
             announcement, using the configured discovery address or the PC's addresses. It uses
             the configured registration port or the radio's registration ports and requests the
             named GUIClient, otherwise the sole client where available. The session requires API
             version 1.4.0.0. It takes only free channels or its own and can run with fewer
             slices or without audio for a slice. */
        require 'CL-013-07' { in :>> link = link; }
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-013-04'> 'Only the shack\'s slices and streams on a shared radio' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* The cat connection MUST change or close only the shack's slices and accept only
             its current session's streams from its radio. A returning slice is identified by
             letter, while a stream identity from a past session gives no right to its samples. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-013-07'> 'Tuning a slice of the shack' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* The cat connection MUST confirm a FlexRadio slice's requested dial and USB data
             mode against its status. A refusal or readback mismatch fails setup, or during
             operation leaves a difference the twin cannot correct. */
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-013-09'> 'Transmitting through a FlexRadio' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* For FlexRadio transmission the cat connection MUST carry key, release and their
             confirmation, and transmitAudio must carry the approved station's audio. */
        @NotStated {
            what = "The FlexRadio key, release, confirmation and audio transport are unspecified. "
                + "The receive session offers no keyOverLink.";
        }
        @BuildStatus { build = BuildProgress::planned; }
    }

    requirement <'CL-008-06'> 'One CAT exchange at a time' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* The CAT connection MUST serialize exchanges through Hamlib and use fresh answers
             for confirmation. A late call can delay the next command but cannot confirm the
             expired exchange. The controller distinguishes rejection, unsupported operations,
             protocol errors, timeouts and port failures. An unavailable reading can leave a
             value absent, and confirming an unreadable setting relies on the radio accepting it.
             An isolated failed poll or unanswered correction read can leave the link and last
             report intact, but repeated failures can end it. An unanswered set command can
             lose the link, and so can a failed port or a call that remains stuck, at any
             exchange. Otherwise a missing, refused or unintelligible answer about the attenuator
             or the preamp, to a question or to a command, does not count towards the loss of the
             link.
             The first poll must finish before a new CAT slice becomes live or a key goes out. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-021'> 'Failed exchanges and the radio link' {
        subject link : WsjtRustRadioController::CatLink;
        objective { verify 'CL-008-06'; }
    }

    verification <'TC-009-019'> 'The exchanges through Hamlib with the radio' {
        subject link : WsjtRustRadioController::CatLink;
        objective { verify 'CL-008-06'; }
    }

    verification <'TC-009-023'>
    'After a radio is opened, Hamlib keeps no value to give as its answer, whatever it does by itself'
    {
        subject link : WsjtRustRadioController::CatLink;
        objective { verify 'CL-008-06'; }
    }

    requirement <'CL-008-21'> 'The radio link log' {
        subject link : WsjtRustRadioController::CatLink;
        @ImplementedIn {
            module = "crates/radiocontroller/src/link/cat.rs; "
                + "crates/shack/src/operating_system.rs";
        }
        doc /* The cat connection MUST give the radio link log in the local Logs folder the time,
             request and failure of a rejected, timed out or unintelligible exchange or a port
             failure. Unavailable operations, exchanges cancelled by closing and missing,
             refused or unintelligible answers to a reading of the attenuator or the preamp
             ('CL-008-22') are omitted except for port failures. A line that cannot be written
             is lost without holding up the radio. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-020'> 'The failed exchanges with the radio logged' {
        subject link : WsjtRustRadioController::CatLink;
        objective { verify 'CL-008-21'; }
    }

    requirement <'CL-044-22'> 'The serial ports of the PC' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* For CAT the controller MUST seek the radio only on serial ports and enumerate the
             PC's serial ports without opening them, in port number order from COM1 through
             COM256. It gives the available device details and an empty list if enumeration
             fails. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-025'> 'The serial ports read, none opened' {
        subject link : WsjtRustRadioController::CatLink;
        objective { verify 'CL-044-22'; }
    }

    requirement <'CL-044-24'> 'Where the radio is attached' {
        subject link : WsjtRustRadioController::CatLink;
        doc /* The cat connection MUST give settings the CAT model and available container and
             USB parent of the radio's port (radioPlace) each time the radio through CAT answers,
             also at its kept place (catPlace), so settings can identify the radio's
             AudioEndpoints. Without a CAT result and while the link is missing, radioPlace
             is absent, so that each return of the radio reaches the settings as a change. */
        require 'CL-044-22' { in :>> link = link; }
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-044-039'> 'A serial port that comes back is asked next' {
        subject radioController : WsjtRustRadioController::RadioController;
        objective { verify 'CL-044-15'; }
    }

    verification <'TC-044-040'> 'A radio switched on again is found within seconds' {
        subject radioController : WsjtRustRadioController::RadioController;
        objective { verify 'CL-044-15'; }
    }

    requirement <'CL-008-02'> 'The slice audio' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* The slice twin MUST give Receive timed AudioBlocks from the first channel while
             audioReady holds. The first block of a new stream marks newStart and a measured loss
             within it appears as gapSamples on the next block. Silent frames keep their place,
             and missing timestamps alone do not imply loss. */
        require 'CL-007-11' { in :>> sliceTwin = sliceTwin; }
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-008-19'> 'The slice audio true to the packets' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* Conversion SHOULD preserve the level and timing of signals in Receive's passband
             and suppress frequencies that would fold into it. */
        @DesignGoal;
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-007-11'> 'The slice audio tied to the PC clock' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        doc /* The slice twin MUST give the first sample time of each block on the PC clock
             supplied by shack time, including gaps in elapsed time. It uses that clock directly
             if the first arrival time is missing. A clock adjustment can move the time without
             starting a new stream. */
        @BuildStatus { build = BuildProgress::built; }
    }

    requirement <'CL-009-15'> 'The frames of a transmission\'s audio played' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        doc /* The transmitter twin MUST give AudioEnded once the sound of the last frame of a
             waveform has left the radio, and in time for transmit's release deadline
             ('CL-009-03'). Until then the approval and the key stay, so that the end of the
             signal is not cut off.
             If a halt, a withdrawn approval, or a lost or changed output comes before AudioEnded,
             also after the last frame was played, there is no AudioEnded. */
        @BuildStatus { build = BuildProgress::built; }
    }

    verification <'TC-009-031'>
    'The PTT released after the end of a transmission has left the radio'
    {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-009-15'; verify 'CL-008-09'; }
    }

    verification <'TC-008-008'> 'The frames of a transmission\'s audio played to their end' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-009-15'; }
    }

    verification <'TC-009-024'> 'The dial restored after a temporary shift' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-008-13'; verify 'CL-008-09'; }
    }

    verification <'TC-044-036'> 'Only valid power and drive reach the radio' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-044-12'; }
    }

    verification <'TC-009-025'> 'Audio loss while a station has the transmitter' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-009-09'; verify 'CL-009-06'; verify 'CL-009-15'; }
    }

    verification <'TC-009-026'> 'One transmitter shared between stations' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-009-17'; }
    }

    verification <'TC-044-037'> 'The transmit signal watched through a fault' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-044-14'; verify 'CL-044-21'; }
    }

    verification <'TC-009-027'> 'Audio starts after confirmation and stops at a halt' {
        subject transmitterTwin : WsjtRustRadioController::TransmitterTwin;
        objective { verify 'CL-009-06'; verify 'CL-009-15'; }
    }

    verification <'TC-008-010'> 'The band held through the Tune check and release' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        objective { verify 'CL-008-11'; }
    }

    verification <'TC-008-013'>
    'The exact limit of a dial frequency chosen at the ends of a band'
    {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        objective { verify 'CL-008-11'; }
    }

    verification <'TC-008-011'> 'A gap and a new start in the timed slice audio' {
        subject sliceTwin : WsjtRustRadioController::SliceTwin;
        objective { verify 'CL-008-02'; verify 'CL-007-11'; }
    }
}
