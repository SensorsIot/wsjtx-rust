package WsjtRustClubLog {
    doc /* Club Log. */
    private import WsjtRustSettings::MostWantedListPort;

    part def ClubLog {
        port mostWantedListPort : ~MostWantedListPort;
    }
}
