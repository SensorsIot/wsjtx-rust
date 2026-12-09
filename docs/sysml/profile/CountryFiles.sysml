package WstxCountryFiles {
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import ScalarValues::*;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    doc /* The requests to country-files.com and their answers: the profile asks for the
         newest CountryFile of AD1C, cty.dat. */

    item def CountryFileQuery :> Read {
        doc /* Ask for the file: one GET for sourceUrl, with the header User-Agent
             "WSTX-Rust/<version>", where <version> is the version of the program. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Configuration "
                + "on_CTY_download_button_clicked, the source of Download Latest CTY.dat";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute sourceUrl : String = "http://www.country-files.com/bigcty/cty.dat";
        attribute answerMaxSeconds : Integer = 20 {
            doc /* The longest the profile waits for the answer of a query; a query without
                 an answer within it fails. */ }
    }
    item def CountryFileDownload :> Answer {
        doc /* The answer: the text of the file. Only an answer with the status 200 is a
             file. */
        ref item request : CountryFileQuery { doc /* The query it answers. */ }
        attribute text : String;
    }
    port def CountryFilesPort {
        doc /* Written from the profile's side; the service has the conjugate. A CountryFileQuery
             is answered by one CountryFileDownload. Each query goes on a connection of its own,
             which closes after the answer (Connection: close); its answer comes on that
             connection. */
        out item query : CountryFileQuery;
        in item download : CountryFileDownload;
    }
    interface def CountryFiles {
        doc /* The profile and country-files.com. */
        end profile : CountryFilesPort;
        end service : ~CountryFilesPort;
    }
}
