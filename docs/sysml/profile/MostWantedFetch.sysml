package WstxMostWantedFetch {
    private import ScalarValues::*;
    private import WstxProfilePart::ProfileService;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-039-30'> 'The Most Wanted list fetched' {
        subject profile : ProfileService;
        doc /* On each UpdateMostWanted the profile MUST fetch the Most Wanted list of Club
             Log, save the list it takes for the shack, and end with SavedSharedFiles or
             SaveFailed (MostWantedFile).
             An UpdateMostWanted sends one MostWantedQuery; the profile sends none by
             itself.
             A MostWantedDownload is taken as a list when it is what that item says, each
             row with its limits. Every other outcome fails with downloadFailed and a
             detail: for an answer with another status than 200, a redirect among them,
             "status", one space and the status of the answer (status 404); "the reply is not
             a Most Wanted list" for an answer of status 200 that is no list; for every other
             failure (a connection that fails, no answer within
             MostWantedQuery::answerMaxSeconds, an answer without a status line) a text that
             names it, as the system words it.
             A list that is taken is written to mostWanted.json with the UTC date of the
             download, as profile.json is written, under the file's lock, and
             SavedSharedFiles gives it; a list that cannot be written fails with
             storageUnavailable. A failed fetch leaves the saved list as it is. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    attribute def MostWantedFile {
        doc /* The file in which the profile saves the Most Wanted list: mostWanted.json in
             the shack's folder (ShackFolder). The object has the keys schemaVersion (1),
             date and list. date is the UTC date of the PCClock
             when the list was taken, written YYYY-MM-DD. list is an object from rank to
             number, as MostWantedDownload says: 1 or more members, each with a rank (a whole
             number from 1, as text) as its name and an ADIF number (a whole number from 1 to
             9999, as text or as a number) as its value, no number twice; the profile writes
             each number as text. Without the file there is no list.
             It cannot be used when it is not a JSON object, its schemaVersion is not 1, its
             date is not a text, or its list is not of this form. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-039-055'> 'The Most Wanted list fetched from Club Log' {
        subject profile : ProfileService;
        @CaseLevel { level = 3; }
        objective { verify 'CL-039-30'; }
    }
}
