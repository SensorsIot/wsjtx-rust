package WstxLogbookUpload {
    private import WstxTerms::Limits;
    private import ScalarValues::*;
    private import WstxWebPart::WebAdapter;
    private import WstxStationLink::UploadReservation;
    private import WstxStationLink::UploadChunk;
    private import WstxStationLink::UploadAnswer;
    private import WstxStationLink::UploadFailed;
    private import WstxStationLink::UploadCondition;
    private import WstxStationLink::LinkResponse;
    private import WstxLogControl::UpdateFromFile;
    private import WstxLogControl::UpdateResult;
    private import WstxLogControl::LogRefused;
    private import WstxLogControl::LogFailed;
    private import WstxStationCommands::StationRefused;
    private import WstxModelBindings::ImplementedIn;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    doc /* The upload of a logbook file from the browser, in parts. */

    requirement <'CL-003-13'> 'A logbook file uploaded in parts' {
        subject web : WebAdapter;
        in ref backend : WstxShack::Backend;
        doc /* When the browser reserves an upload of a logbook file, web MUST take the file in
             parts, hand it whole to the supervisor once as UpdateFromFile, and give the
             browser its progress and its result (Upload, UploadAnswer).
             The checks of a reservation (UploadReservation) come after those of
             WstxListener::'CL-003-08' (the route, Origin, the media type, the size, the
             body's form), in this order; the first that fails answers, and the order counts:
             1. An id that is not a UUID of version 4 in lower case: invalidRequest, field id.
             2. A total_bytes that is not a JSON integer: invalidRequest, field total_bytes;
             0: outOfRange, field total_bytes; above WebLimits::uploadBytesMax: requestTooLarge,
             field total_bytes.
             3. A sha256 that is not 64 lower-case hexadecimal digits: invalidRequest, field
             sha256.
             4. Another profile: wrongProfile; else another StationRun: stateConflict
             (WebContext).
             5. The id of the upload with its size and SHA-256: its view, and nothing else;
             with another size or SHA-256: stateConflict.
             6. Another id while the upload is in uploading and has had a reservation or part
             less than UploadLimits::idleSeconds ago: busy.
             A reservation that passes starts a new upload, in the place of one that has had
             no reservation or part for idleSeconds.
             Its checks of a part (UploadChunk) stand in steps 3, 5 and 6 of CL-003-08: step 3
             takes application/octet-stream for a part; step 5 checks its id's form and its
             Content-Range (exactly one, of the form bytes start-end/total, the end below the
             total, its length that of the bytes: else invalidRequest); step 6, in this order:
             an id that is not the upload's: notFound; the upload not in uploading:
             stateConflict; a total that is not the reserved size, or a start that is not the
             bytes taken: stateConflict.
             Reservation checks 5 and 6 cannot both apply: 5 is about the upload's own id, 6
             about another. A part's notFound (an id not the upload's) and stateConflict (an
             upload not in uploading) cannot both apply. Every other two neighbouring checks can
             both apply, and the first decides.
             A read of the view of an id that is not the upload's is notFound.
             While the supervisor takes the file, every request at the routes of the upload
             (WstxStationLink::Transfers) that passes steps 1 to 5 of WstxListener::'CL-003-08'
             waits until the answer to the UpdateFromFile has come, and is then taken in the
             state that follows: a reservation of any id, a part and a read of the view.
             When the last part has come and the file's SHA-256 is not the one reserved, the
             upload fails: web answers that part with UploadFailed (integrityMismatch) and
             gives the supervisor nothing.
             When the last part of the upload has come and its SHA-256 is the one reserved,
             web gives the UpdateFromFile of that upload on its port supervisor
             (WstxStationAuthority::'CL-006-07'), with the whole file and the reservation's
             profile_id and boot_id, the upload's id its commandId, and answers that last part
             with the answer that comes back on that port and names that UpdateFromFile: with
             the log's UpdateResult, UploadAnswer completed with that UpdateResult; with the
             log's LogRefused or LogFailed or the supervisor's StationRefused, that answer as
             it came, and the upload is failed.
             A read of the view gives the bytes taken, the state, and with completed the
             UpdateResult, with failed the refusal or failure.
             A reservation is answered 201 when it is new and 200 when it is given again; a
             part that is not the last 202; the last part 201 with completed. */
        require WstxStationAuthority::'CL-006-07' {
            in :>> supervisor = backend.supervisor; in :>> backend = backend; }
        @ImplementedIn {
            module = "server/src/log/logbook_http.rs; server/src/log/logbook.rs";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def UploadLimits :> Limits {
        doc /* The idle time after which an upload does not count as running. */
        attribute idleSeconds : Integer = 60 {
            doc /* How long an upload in uploading keeps its place without a reservation or a
                 part. */ }
    }

    state def Upload {
        doc /* The upload of a logbook file. It is given as UploadAnswer::condition, each literal
             of UploadCondition the name of one state; in none there is no view. A reservation
             given again, a read of the view, and every request a rule of 'CL-003-13' refuses
             are answered as its rules say and change no state; in updating every request at
             the routes of the upload that passes steps 1 to 5 of WstxListener::'CL-003-08'
             waits, a reservation of another id among them, and is then taken in the state
             that follows ('CL-003-13'). An answer of the supervisor comes in updating only:
             it names the one UpdateFromFile. Any other event changes no state. */
        ref part web : WebAdapter;
        attribute reservationNew : Boolean {
            doc /* True for a reservation of an id other than the upload's that passes the
                 rules of 'CL-003-13'. */ }
        attribute idleOver : Boolean {
            doc /* True when the upload has had no reservation or part for
                 UploadLimits::idleSeconds. */ }
        attribute chunkFits : Boolean {
            doc /* True for a part that passes the rules of 'CL-003-13'. */ }
        attribute chunkLast : Boolean {
            doc /* True for a part that ends with the last byte of the file. */ }
        attribute hashMatches : Boolean {
            doc /* True when the SHA-256 of the whole file is the one reserved. */ }

        entry; then idle;
        state idle {
            doc /* Groups none, completed and failed; it has no meaning of its own. */
            entry; then 'none';
            state 'none';
            state completed;
            state failed;
        }
        state uploading;
        state updating;

        transition reserved first idle accept UploadReservation via web.client
            if reservationNew
            do send new UploadAnswer(condition = UploadCondition::uploading) via web.client
            then uploading;
        transition replaced first uploading accept UploadReservation via web.client
            if reservationNew and idleOver
            do send new UploadAnswer(condition = UploadCondition::uploading) via web.client
            then uploading { doc /* The view of the new upload. */ }
        transition chunkTaken first uploading accept UploadChunk via web.client
            if chunkFits and not chunkLast
            do send new UploadAnswer(condition = UploadCondition::uploading) via web.client
            then uploading;
        transition lastChunk first uploading accept UploadChunk via web.client
            if chunkFits and chunkLast and hashMatches
            do send new UpdateFromFile() via web.supervisor then updating;
        transition mismatch first uploading accept UploadChunk via web.client
            if chunkFits and chunkLast and not hashMatches
            do send new UploadFailed() via web.client then idle.failed {
            doc /* Its reason integrityMismatch. */ }
        transition updated first updating accept UpdateResult via web.supervisor
            do send new UploadAnswer(condition = UploadCondition::completed) via web.client
            then idle.completed;
        transition logRefused first updating accept LogRefused via web.supervisor
            do send new LinkResponse() via web.client then idle.failed {
            doc /* The log's refusal, as it came. */ }
        transition logFailed first updating accept LogFailed via web.supervisor
            do send new LinkResponse() via web.client then idle.failed {
            doc /* The log's failure, as it came. */ }
        transition stationRefused first updating accept StationRefused via web.supervisor
            do send new LinkResponse() via web.client then idle.failed {
            doc /* The supervisor's refusal, as it came. */ }
    }

    verification <'TC-003-005'> 'The upload of a logbook file' {
        subject web : WebAdapter;
        @CaseLevel { level = 1; }
        enum def ViewRead {
            enum 'none'; enum betweenParts; enum whileUpdating;
            enum afterEnd { doc /* After the answer to the last part. */ }
        }
        in again : Boolean default false { ref varies :> web.client.uploadReservation; }
        in afterIdle : Boolean default false { ref varies :> web.client.uploadReservation; }
        in readView : ViewRead default ViewRead::'none' { ref varies :> web.client.http; }
        in outcome : Boolean default false {
            doc /* true: the supervisor answers the UpdateFromFile with LogRefused, LogFailed
                 or StationRefused; its run reads the view after that answer too. */
            ref varies :> web.supervisor.answers; }
        objective { verify 'CL-003-13'; }
    }
}
