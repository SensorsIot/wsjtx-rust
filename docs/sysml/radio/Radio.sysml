package WstxRadioPart {
    private import WstxTerms::Adapter;
    private import WstxTerms::Service;
    private import WstxRadioControl::RadioControl;
    private import WstxRadioControl::RadioAccess;
    private import WstxKeying::Keying;
    private import WstxCat::CATPort;
    private import WstxModelBindings::ImplementedIn;

    part def RadioService :> Service {
        doc /* Radio control keeps the station's connection to the radio the profile names,
             keeps the radio at the settings the station wants, keys and releases the
             transmitter for Tx control, reads its meters, reports whether the radio is
             ready, finds the radio that answers when the profile's does not, and sets the
             radio's menu items on the operator's request.
             The radio is the operator's choice from Hamlib's list (ControlSelection::rigModel);
             radio control has the rules of the radios its catalogue names (RigModel), today
             the IC-7300. It reaches the radio through the CAT adapter on a serial port; on
             a profile of a radio's native network connection it reaches no radio by CAT;
             WstxCatControl::'CL-009-12' says how it keys such a radio.
             It reports its readiness on Tx control and on supervisor; on backend it uses the
             CAT adapter and reports nothing. */
        @ImplementedIn {
            module = "server/src/radioControl/mod.rs; server/src/radioControl/actor.rs; "
                + "server/src/radioControl/executor.rs; server/src/radioControl/catalogue.rs; "
                + "server/src/radioControl/setup.rs; server/src/radioControl/codec.rs; "
                + "server/src/radioControl/cat_lifecycle.rs; "
                + "server/src/radioControl/radio_agc.rs; server/src/radioControl/radio_setup.rs; "
                + "server/src/radioControl/radio_connection.rs";
        }
        port supervisor : ~RadioControl {
            doc /* The supervisor: the configuration, the records, the wanted dial, the
                 station's OperatingMode, the discovery, the new attempt, the setup requests
                 and the end of the StationRun in; the readiness, the status, the records to
                 save and the answers out. */ }
        port txControl : ~Keying {
            doc /* Tx control: the key, the release, the check and the meters. */ }
        port backend : RadioAccess {
            doc /* The CAT adapter: the serial port of the radio and the list of the PC's
                 ports. */ }
    }

    part def CATAdapter :> Adapter {
        doc /* Joins radio control to the serial ports of the PC: it lists them, opens one
             for this station alone with its keying lines off, passes CATPackets out and bytes
             in, and closes it. Its station is the one station of the PC that reaches a radio
             by CAT (WstxRequirements::'FR-022').
             It reports no readiness of its own: the state of the connection to the radio
             is radio control's (WstxCatControl::RadioLink). */
        @ImplementedIn {
            module = "server/src/radioControl/windows.rs; server/src/radioControl/radio_setup.rs";
        }
        port serial : ~RadioAccess { doc /* Radio control. */ }
        port radio : CATPort { doc /* The radio on its serial link. */ }
    }
}
