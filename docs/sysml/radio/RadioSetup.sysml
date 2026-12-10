package WstxRadioSetup {
    private import ScalarValues::*;
    private import WstxRadioPart::RadioService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelNotes::NotStated;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-044-10'> 'The settings radio control keeps on the radio' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* Radio control MUST keep every setting of its radio's list (RigModel::held) that
             has a wanted value at that value on the radio of a ready connection, check it
             while the switch is released, and set back every difference; the station's
             value is the only source (HeldSettings).
             The radio's value is never taken as a wanted value. A control of the radio
             that is not on its radio's list is not read, and nothing reacts to it.
             Radio control reads the held settings in the cycles of the reads (CL-008-04):
             the frequency and the RadioMode in every cycle, and every other held setting once
             in each receive period and never while the station transmits: in the first cycle
             with the switch released once a Period of the OperatingMode of the last
             StationOperatingMode (WstxModeProcessing::OperatingModeFigures) has passed since
             its last read. Before the first StationOperatingMode only the first cycle of a
             connection reads them. It compares each reading, the fact that read sets
             (CL-008-05), with its wanted value in the radio's own steps. A difference begins
             a restore at once: a setting changed at the radio is set back after its next
             read.
             A reading of the frequency or the RadioMode in a cycle of reads that differs, in
             the radio's own steps, from the confirmed fact before it is a change made at the
             radio: radio control gives the supervisor ChangedAtRadio for it, also while the
             frequency has no wanted value. Its own change and restore leave no such reading,
             since each leaves the fact not confirmed until its readback sets it (CL-008-05),
             and nor does its split (WstxCatControl::'CL-008-13').
             A restore sets every held setting that differs by the steps of CL-044-09, in
             the order of RigModel::held. One restore runs at a time; a difference found
             during it is set back by the next.
             The first cycle of a new connection reads every held setting and restores what
             differs.
             A WantedDial, and a ControlAssignment that changes a wanted value, change the
             wanted values at once, and the settings that change are set as a restore. A
             WantedDial with a frequency outside RigModel::dialRange is refused (DialRefused)
             and changes no wanted value. Any other is answered with DialHeld and the facts
             once each setting it changed reads back, at once when it changed none, and with
             DialFailed otherwise: unavailable while no connection is ready; notAsSet while
             settingsNotAsSet applies on a profile that keys over CAT; the error of the change
             that failed. These are checked in this order, before the change is sent; the
             first that applies answers, and the order counts: the refusal, unavailable,
             notAsSet. Every two neighbouring checks can both apply, and the first decides.
             WantedDials are carried out in the order they come; each is answered with
             DialHeld, DialFailed or DialRefused before the next is taken, and the wanted
             values are those of the last one not refused.
             A restore or a change that the radio refuses or reads back with another value
             (it ends with rejected or readbackMismatch, CL-044-09) could not set the setting
             back: settingsNotAsSet applies (CL-009-09), with no new bound and no retry. One
             that ends the connection, by its own failure (CL-008-06) or by a failure of the
             connection before the confirmation (RadioLink::failed), is a connection lost
             and makes no fault: linkLost applies (CL-009-09), and the first cycle of the
             next connection restores what differs. One that an asked close cancels makes
             no fault either, and the first cycle of the next connection restores what
             differs.
             While settingsNotAsSet applies on a profile that keys over CAT, nothing is
             written to the radio for the held settings until a Tune check (CL-009-11); the
             wanted values may change meanwhile, and the check restores against those of
             its moment. On any other profile no restore follows by itself while it applies,
             but a WantedDial is carried out and a new connection gets its first restore;
             it ends at a reading that complies, or when such a change or restore is
             confirmed.
             Nothing is read or restored while the radio may be keyed (CL-008-09); a
             difference that arose then is found and set back after the release. A
             KeyTransmitter that comes while a restore or a change runs is keyed after its
             readbacks (CL-008-09).
             The menu items held are those of RadioRecords::applied as the supervisor last
             gave it: at station start (WstxStationAuthority::'CL-005-08') and as saved after
             an ApplyRecommended completed (CL-044-04).
             A radio found by discovery is kept at the same wanted values (CL-044-15).
             RadioStatus::held gives each held setting that has a wanted value and whether
             its last reading is that value; the readings stand in RadioStatus::facts. */
        @DiffersFromSource {
            what = "WSJT-X at the behaviour baseline takes a changed dial of the radio as the "
                + "operating frequency (OperatingFrequency::observe) and sets nothing back; "
                + "the station's wanted value is the only source of a held setting, and a "
                + "change made at the radio is set back ('CL-044-10').";
        }
        require WstxCatControl::'CL-044-09' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        assume WstxRadioFacts::'CL-008-05' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        assume WstxCatControl::'CL-008-04' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        assume WstxCatControl::'CL-008-09' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        assume 'CL-044-04' { in :>> radioControl = radioControl; in :>> backend = backend; }
        assume WstxStationAuthority::'CL-005-08' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def HeldSettings {
        doc /* The wanted values of the held settings.
             frequency: WantedDial::dialFrequencyHz; present while a band is selected.
             radioMode: the RadioMode for FT8 and FT4 of the radio, its data included
             (WstxRadioControl::IC7300RigModel).
             agc: RadioConfig::agc.
             rfPower: the entry of RadioConfig::powers for WantedDial::band.
             split: on with ControlAssignment::split rig, off otherwise.
             vox: off.
             a menu item: its value in RadioRecords::applied.
             A setting without a wanted value is not held. */
    }

    verification <'TC-044-009'> 'The held settings' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        enum def HoldTrigger {
            enum wantedDial; enum differenceRead; enum assignment; enum applied;
        }
        enum def PTTProfile {
            enum keysOverCAT;
            enum other { doc /* Needs a restore that is not confirmed. */ }
        }
        in bandSelected : Boolean default true {
            ref varies :> radioControl.supervisor.dial.dialFrequencyHz; }
        in trigger : HoldTrigger default HoldTrigger::wantedDial {
            ref varies :> radioControl.supervisor.dial;
            ref variesToo :> radioControl.backend.received;
            ref variesAlso :> radioControl.supervisor.assignment;
            ref variesFurther :> radioControl.supervisor.savedRecords.records.applied; }
        in keyDuring : Boolean default false { ref varies :> radioControl.txControl.key; }
        in profile : PTTProfile default PTTProfile::keysOverCAT {
            ref varies :> radioControl.supervisor.assignment.config.control.ptt;
            ref variesToo :> radioControl.supervisor.assignment.native; }
        objective { verify 'CL-044-10'; }
    }

    attribute def SearchTimes {
        doc /* The time of a search for radios. */
        attribute searchMaxSeconds : Integer = 40 {
            doc /* From the start of a discovery to the last port it opens. */ }
    }

    attribute def IC7300Menu {
        doc /* The menu items of the IC-7300 that an ApplyRecommended sets, in this order,
             each with its recommended value: usbSend, usbKeyingCw and usbKeyingRTTY OFF, so
             that no serial line keys the transmitter; dataMod USB, so that the transmit audio
             comes from the station; civTransceive OFF. */
        @FollowsSource {
            reference = "Icom IC-7300 Full Manual A7292-4EX-12a, section 19, the 1A 05 menu "
                + "items 0065 to 0080";
        }
    }

    attribute def CIVSearch {
        doc /* How the radios of Icom's CI-V family are found on a serial port.
             Only a port on a serial adapter of the family is opened: the Silicon Labs
             CP210x with the USB vendor 10C4 and product EA60.
             The radio is asked for its radio identity at 9600, 19200, 38400 and
             115200 bits per second in this order: first every radio on the link at once
             (the broadcast address), and when none answers, the address of each known
             model. The asking ends at the first rate at which a radio answered.
             An answer is an identity from a radio's address to the controller's E0; the
             echo, a collision, other CATPackets and noise are not.
             The known models, by identity and address: IC-7300 at 94, the radio icom.ic7300
             (WstxRadioControl::IC7300RigModel), which the station can control; IC-705 at A4,
             IC-9700 at A2 and IC-7610 at 98, which it names only. An identity it does not
             know has no name.
             The search sends the reads of the radio identity, and no other CATPacket.
             The endpoint of a radio found is that of IC7300ConnectionRules with the port, the
             rate and the address the radio answered at:
             icom7300://COMn?baud=<rate>&radio=<address>&controller=e0, the radio's address
             in two lower-case hexadecimal digits. */
        @FollowsSource {
            reference = "Icom IC-7300 Full Manual A7292-4EX-12a, section 19, CI-V command "
                + "table: the frame, the read of the transceiver ID, the broadcast address and "
                + "the address 94 of the IC-7300";
        }
    }

    requirement <'CL-044-24'> 'Where the profile\'s radio is attached' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* On a ReadPlace, radio control MUST answer with where the profile's radio is
             attached to the PC (PlaceAnswer), from the PortsAnswer that answers its ReadPorts
             (WstxCatAdapter::'CL-044-22'), without opening a port.
             PlaceAnswer::place is the RadioPlace of the port the profile's endpoint names: the
             model of the profile's radio and the port's PortEntry::container and
             PortEntry::usbParent.
             It is absent while the profile controls no radio by CAT on a port that is
             present, and when the CAT adapter answers PortsUnreadable. */
        require WstxCatAdapter::'CL-044-22' { in :>> catAdapter = backend.catAdapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-044-027'> 'The place of the profile\'s radio read' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        in profilePort : Boolean default true {
            ref varies :> radioControl.supervisor.assignment.config.control;
            ref variesToo :> radioControl.backend.ports; }
        objective { verify 'CL-044-24'; }
    }

    requirement <'CL-044-04'> 'The recommended menu items set on the operator\'s request' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* Radio control MUST set the recommended menu items of the connected radio,
             for a radio the product supports whose element has a menu (IC7300Menu), only on
             the operator's request.
             An ApplyRecommended is refused with connectionConflict for another connection
             than the current one (ApplyRecommended::connectionNumber); with
             radioUnavailable unless the connection is ready; with transmitting while the
             radio may be keyed; with unsupportedRadio when the radio answers the read of
             its identity with another than that of its radio (CIVSearch); the read of the
             identity changes nothing, so this is a refusal. It fails (SettingsFailed), and
             nothing is written, when that read or the first reads of the items fail
             (CL-008-06): SettingsFailed gives the error, and the item when the read of an
             item failed.
             These are checked in this order; the first that applies answers, and the order
             counts: radioUnavailable while no connection is open; connectionConflict;
             radioUnavailable while the connection is not ready; transmitting; the read of
             the identity failed; unsupportedRadio; a first read of an item failed.
             radioUnavailable while the connection is not ready and transmitting cannot both
             apply, since the radio may be keyed only on a ready connection. Every other two
             neighbouring checks can both apply, and the first decides.
             The read of the radio's identity and each first read of an item are one
             CATExchange on the connection (WstxCatControl::'CL-008-06').
             It reads the items an ApplyRecommended sets (IC7300Menu) and sets, in their
             order, each one that differs from its recommended value. An item the radio does
             not give is not set. With nothing to set, nothing is written.
             Every item is set by the steps of CL-044-09. The first item that fails ends the
             request with SettingsFailed, which names it, the error and the items written
             before it.
             An ApplyRecommended that ends without a failure is completed and answered with
             SettingsOutcome: RadioRecords::applied becomes the items it sets (IC7300Menu)
             that the radio gives, at their recommended values, and radio control hands
             RadioRecords over to be saved (SaveRadioMemory); it counts from the RadioMemory
             that names it (RadioMemory::request) with RadioRecords saved
             (WstxStationAuthority::'CL-005-13'), and its items are held from then on
             (CL-044-10).
             The values before an ApplyRecommended are not kept, and nothing sets them
             back. */
        require WstxCatControl::'CL-008-06' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        require WstxCatControl::'CL-044-09' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        require WstxStationAuthority::'CL-005-13' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-044-003'> 'The recommended menu items set' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        in differ : Boolean default true { ref varies :> radioControl.backend.received; }
        objective { verify 'CL-044-04'; }
    }

    requirement <'CL-044-15'> 'The profile\'s radio found' {
        subject radioControl : RadioService;
        in ref backend : WstxShack::Backend;
        doc /* On each DiscoverRadio, radio control MUST make sure, by reading only, which
             radio is the profile's, and take the radio that answers on another port when the
             profile's own does not answer (SearchTimes).
             The supervisor gives DiscoverRadio at station start, after a save of the station
             config that changes a setting of the radio (WstxProfileAccess::StationConfig::radio),
             after a save of the shack's settings that switches RadioShackConfig::radioDiscovery
             on, and before a Tune while no radio is connected (WstxStartup::'CL-005-09',
             WstxStationAuthority::'CL-006-07').
             With RadioShackConfig::radioDiscovery false the answer is RadioKept, and no port is
             listed or opened. So it is on a profile of a radio's native connection.
             A DiscoverRadio is carried out while radio control has no port of its
             connection open (RadioLink off or retryWaiting); one that comes in connecting or
             closing is carried out when RadioLink leaves them for one of those two states.
             One that comes, or waits, while a connection whose radio has answered is kept
             (RadioLink::live.connected), and one in quarantined, is answered with RadioKept,
             and no port is opened for it. The DiscoverRadios are carried out one at a time,
             in the order they come.
             A profile with the ControlMode cat and an endpoint its radio takes keeps its
             radio when the port is present and answers with a radio the station can control;
             no other port is opened.
             The profile's port is asked as the search of the radio's family asks a port,
             whatever its serial adapter; the other ports only where the search opens them
             (CIVSearch). The radio that answers must be one the station can control.
             When the profile's radio is not kept so (its port is absent or cannot be opened,
             or gives no radio the station can control), and on a profile that was never saved
             (DiscoverRadio::profileSaved false), the other ports the search opens
             (CIVSearch) are tried in the order of the PortsAnswer that answers the discovery's
             ReadPorts. The first that can be opened and answers with a radio the station can
             control is the station's radio: RadioDiscovered gives its control, with the
             ControlMode cat, the endpoint of its family's search with the port, the rate and
             the address the radio answered at (CIVSearch), and PTT as the profile had it with
             the ControlMode cat and by CAT otherwise, and its place: the model of its radio
             and the port's PortEntry::container and PortEntry::usbParent. A port that cannot
             be opened is passed over.
             A profile saved with the ControlMode disabled, and one whose endpoint its radio
             does not take, keep their control, and no port is listed or opened.
             With no radio found the answer is RadioKept. The CATPackets sent are those of the
             search, and no other: discovery reads no menu item.
             No port is opened after searchMaxSeconds from the start of the discovery, and
             the asking of a port ends at it.
             A discovered radio keeps the profile's RadioConfig (the AGC and the powers):
             CL-044-10 keeps them on it. */
        require WstxCatControl::'CL-008-06' {
            in :>> radioControl = radioControl; in :>> backend = backend; }
        require WstxCatAdapter::'CL-044-22' { in :>> catAdapter = backend.catAdapter; }
        require WstxCatAdapter::'CL-008-16' { in :>> catAdapter = backend.catAdapter; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-044-020'> 'The profile\'s radio discovered' {
        subject radioControl : RadioService;
        @CaseLevel { level = 1; }
        enum def SavedRadio {
            enum answers;
            enum notAnswering {
                doc /* Needs a radio the station can control on another port. */ }
            enum neverSaved {
                doc /* Needs a radio the station can control on another port. */ }
            enum noSearch;
        }
        enum def LinkAtDiscovery {
            enum noConnection;
            enum connected { doc /* Needs a connection whose radio has answered. */ }
            enum closing {
                doc /* Needs a ControlAssignment that is another radio connection while a
                     connection is open, and the DiscoverRadio while its port closes. */ }
        }
        in saved : SavedRadio default SavedRadio::answers {
            ref varies :> radioControl.supervisor.assignment.config.control;
            ref variesToo :> radioControl.supervisor.discover.profileSaved;
            ref variesAlso :> radioControl.backend.accessFailed;
            ref variesFurther :> radioControl.supervisor.assignment.shared.radioDiscovery;
            ref variesLast :> radioControl.supervisor.assignment.native; }
        in link : LinkAtDiscovery default LinkAtDiscovery::noConnection {
            ref varies :> radioControl.supervisor.discover;
            ref variesToo :> radioControl.backend.closed; }
        objective { verify 'CL-044-15'; }
    }
}
