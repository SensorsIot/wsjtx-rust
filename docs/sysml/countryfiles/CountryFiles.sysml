package WsjtRustCountryFiles {
    doc /* country-files.com. */
    private import WsjtRustSettings::CountryFilePort;

    part def CountryFiles {
        port countryFilePort : ~CountryFilePort;
    }
}
