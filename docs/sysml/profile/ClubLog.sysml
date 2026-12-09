package WstxClubLog {
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import ScalarValues::*;
    private import WstxModelNotes::FollowsSource;

    doc /* The requests to the Club Log service and their answers: the station asks for the
         Most Wanted list, the ranks of the DXCCEntities by how much they are wanted. */

    item def MostWantedQuery :> Read {
        doc /* Ask for the list: one HTTP/1.0 GET over HTTPS for sourceUrl, with the
             header User-Agent "WSTX-Rust/<version> (+https://github.com/SensorsIot/wsjtx-rust)",
             where <version> is the version of the program, and the header Accept:
             application/json. The certificate of the service is checked against the
             certificate roots of the operating system. */
        attribute sourceUrl : String = "https://clublog.org/mostwanted.php?api=1";
        attribute answerMaxSeconds : Integer = 20 {
            doc /* The longest the profile waits for the answer of a query; a query without
                 an answer within it fails. */ }
    }
    attribute def MostWantedRow {
        doc /* One entry of the list. */
        attribute rank : String { doc /* A positive whole number, as text. */ }
        attribute adifNumber : String {
            doc /* The ADIF number of a DXCCEntity: a positive whole number below
                 10000, as text or as a number. */ }
    }
    item def MostWantedDownload :> Answer {
        doc /* The answer: a JSON object with one member for each MostWantedRow, the
             rank as its name and the number as its value. Only an answer with the
             status 200 is a list. */
        @FollowsSource {
            reference = "The Club Log service, mostwanted.php with api=1: a JSON "
                + "object from rank to ADIF DXCC number";
        }
        ref item request : MostWantedQuery { doc /* The query it answers. */ }
        attribute rows : MostWantedRow[1..*] { doc /* No number stands twice. */ }
    }
    port def ClubLogPort {
        doc /* Written from the profile's side; the service has the conjugate. A
             MostWantedQuery is answered by one MostWantedDownload. Each query goes on a
             connection of its own, which closes after the answer (Connection: close); its
             answer comes on that connection. */
        out item query : MostWantedQuery;
        in item mostWanted : MostWantedDownload;
    }
    interface def ClubLog {
        doc /* The profile and the Club Log service. */
        end profile : ClubLogPort;
        end service : ~ClubLogPort;
    }
}
