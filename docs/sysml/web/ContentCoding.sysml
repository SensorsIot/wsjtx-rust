package WstxContentCoding {
    private import ScalarValues::*;
    private import WstxWebPart::WebAdapter;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* How web codes the answers of the link to keep them small on a slow link. */

    requirement <'CL-003-09'> 'Answers coded for the thin link' {
        subject web : WebAdapter;
        doc /* While the station serves, web MUST code the answers of the link with gzip where
             the browser accepts it, to keep them small on a slow link.
             A successful GET of a view, a read or a file of the page (a script or a style,
             WstxListener::'CL-003-16') is sent with the content coding gzip when the request's
             Accept-Encoding selects gzip, and without a coding otherwise.
             gzip is selected when Accept-Encoding gives gzip, by name or by *, a weight above
             0 and at least that of identity; identity has the weight 1 unless it is named or
             * names it.
             When no coding is acceptable, a view or a read is answered 406 with no body, and
             a file of the page goes without a coding. 406 is no refusal of the link
             (WstxStationLink::WireRefusalReason): it is the coding's answer, made after the answer
             exists.
             A coded answer keeps its content type, names Accept-Encoding in Vary and carries
             no length of the uncoded body.
             Every other answer, the page itself and its manifest, the export, the upload,
             mcp's answers and the messages on a socket go without a coding. A request's own
             body is never coded. */
        @FollowsSource {
            reference = "RFC 9110 sections 8.4 and 12.5.3 (content coding, Accept-Encoding); "
                + "RFC 1952 (gzip)";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-003-003'> 'The coding of the answers' {
        subject web : WebAdapter;
        @CaseLevel { level = 1; }
        enum def CodingChoice { enum gzip; enum notChosen; enum neither; }
        enum def CodedAnswer {
            enum viewOrRead;
            enum file { doc /* Shows its effect with acceptEncoding neither. */ }
            enum other;
        }
        in acceptEncoding : CodingChoice default CodingChoice::gzip {
            ref varies :> web.client.http.fields; }
        in answer : CodedAnswer default CodedAnswer::viewOrRead {
            ref varies :> web.client.http.path; }
        objective { verify 'CL-003-09'; }
    }
}
