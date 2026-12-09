package WstxCountryFile {
    private import ScalarValues::*;
    private import WstxProfilePart::ProfileService;
    private import WstxCountryFileControl::CountryFile;
    private import WstxModelNotes::FollowsSource;
    private import WstxModelNotes::DiffersFromSource;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-055-03'> 'The CountryFile in use' {
        subject profile : ProfileService;
        doc /* While the station runs, the profile MUST hold the CountryFile in use, the one
             it saves in the shack's folder, else the one bundled with the station, give its
             status, and answer each DXCCEntityRequest and each NearestDXCCEntityRequest from
             it (CountryFile, CountryFileStatus, DXCCEntity).
             The requests of a connection are answered in the order they came.
             Each callsign resolves to one DXCCEntity or to none, by these steps in this order:
             1. The callsign is taken without white space at its ends, in upper case.
             2. An empty callsign, a callsign with a character outside ASCII, and a callsign
             that ends in /MM or /AM have no DXCCEntity.
             3. The effective prefix: while the callsign has a "/" and the text after its last
             "/" is a digit, A, M, P, Q, R, QRP, FD, FF, AM, MM, LH, LT or LGT, that "/" and
             the text after it are taken off. If what is left has a "/", it is split at its
             first "/": the left side is the prefix when it is not longer than the right
             side, and else the right side, which may itself hold a "/"; either side may be
             empty. Without a "/" what is left is the prefix.
             4. When the prefix is not the whole callsign and an exact entry is the whole
             callsign, that entry decides.
             5. Otherwise the prefix is shortened from its end one character at a time, from
             the whole prefix down to one character. The first text that is the key of an
             entry decides, if the entry is not exact or the text is the whole callsign; an
             exact entry of a shorter text is passed over.
             6. When no entry decides, an empty prefix among them, the callsign has no
             DXCCEntity.
             7. The answer is the DXCCEntity of the deciding entry, with what that entry says in
             its place for the CQ zone, the ITU zone, the continent and the position; the
             longitude is turned to positive east. When the whole callsign begins with KG4 and
             has neither 3 nor 5 characters, the DXCCEntity is the first DXCCEntity of the file
             whose primary prefix is K, if there is one, still with what the deciding entry says for
             the zones, the continent and the position.
             Every answer with a DXCCEntity carries its ADIF number by DXCCEntityNumbers.
             The shown name is the name with these replacements, every occurrence, in this
             order: "Islands" by "Is.", "Island" by "Is.", "North " by "N. ", "Northern " by
             "N. ", "South " by "S. ", "East " by "E. ", "Eastern " by "E. ", "West " by
             "W. ", "Western " by "W. ", "Central " by "C. ", " and " by " & ",
             "Republic" by "Rep.", "United States of America" by "U.S.A.",
             "United States" by "U.S.A.", "Fed. Rep. of " by nothing, "French " by "Fr.",
             "Asiatic" by "AS", "European" by "EU", "African" by "AF".
             A DXCCEntity known only to the WAE list is then shown as its DXCCEntity by these
             replacements, every occurrence, in this order: "Bear Is." by "Svalbard",
             "Shetland Is." by "Scotland", "AF Italy" by "Italy", "Sicily" by "Italy",
             "Vienna Intl Ctr" by "Austria", "AF Turkey" by "Turkey", "EU Turkey" by
             "Turkey".
             The name itself stays the one of the file.
             The nearest DXCCEntity is the one whose position, as its DXCCEntity line gives it, has
             the smallest great-circle distance to the point; of two equally near, the first in
             the file.
             The file in use is the cty.dat of the shack's folder when it reads as a
             CountryFile, else the bundled file. At the open it is the cty.dat the open read
             (WstxProfileDocument::'CL-005-01' step 11). A cty.dat that the fetch of an
             UpdateCountryFile has just saved (CL-055-06) is in use for every request answered
             after that fetch's answer; one that another station of the shack has saved, from
             the moment the profile has read it anew (WstxProfileDocument::'CL-005-07').
             The profile gives CountryFileStatus on every connection of countryFile at the
             open and whenever another file comes into use, and in every
             SavedSharedFiles.
             A text reads as a CountryFile when it is of this form; the fetch refuses a text
             that does not with the line these rules name (CL-055-06).
             The text is read line by line; a line ends at a line feed, and a carriage return
             before it is not part of the line. A line with at least seven ":" begins a
             DXCCEntity. Its fields, split at ":" and each without white space at its ends, are
             the name, the CQ zone, the ITU zone, the continent, the latitude, the longitude
             positive west, the offset from UTC and the primary prefix; what follows the
             eighth field is not read. The lines after it are the DXCCEntity's entries, whatever
             they hold, up to and including the first line that ends with ";" once white
             space at its end is taken off. These lines, each without white space at its end,
             are joined without anything between them; the last ";" is taken off, and the
             text is split at ",". Every other line is skipped: those before the first DXCCEntity
             line, and those between the ";" of one DXCCEntity and the next DXCCEntity line.
             An entry is taken without white space at its ends. "=" before it makes it an
             exact entry for a whole callsign. Its key ends at the first of "(", "[", "<", "{" and
             "~". An entry with an empty key is skipped, and nothing else of it is read. Each
             of (n) the CQ zone, [n] the ITU zone, <lat/lon> the position (two numbers split
             at "/", the longitude positive west), {XX} the continent and ~n~ an offset from
             UTC (read and not used) is the text after its first opening sign, up to its
             closing sign or to the end of the entry. Keys compare in upper case, and the
             first entry of a key stands. An exact entry of VER and eight digits is the
             version of the file.
             A DXCCEntity whose primary prefix begins with "*" is known only to the WAE list;
             the "*" is not part of the prefix.
             The file is refused, with the line of the DXCCEntity line counted from 1, for: a CQ
             zone that is not a whole number from 0 to 40, or an ITU zone not from 0 to 90, in
             the DXCCEntity line or in an entry; a latitude, a longitude or an offset that is not
             a number; a continent that is none of Continent; an empty primary prefix; a
             shown name (by the replacements above) that is not 1 to 40 printable ASCII
             characters; and a text that ends before the DXCCEntity's ";". A latitude and a
             longitude are taken as written, whatever their value. A file without a DXCCEntity
             line is refused with line 1. Of several faulty DXCCEntities the first in the file is
             named. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: AD1CCty lookup and "
                + "abbreviated_entity_name, Radio effective_prefix, displaytext, and the "
                + "display of DXCCEntities with the extra WAEEntities off";
        }
        @FollowsSource {
            reference = "AD1C's cty.dat as WSJT-X at 0f7d592 reads it "
                + "(logbook/AD1CCty.cpp load_cty); the format has no version of its own";
        }
        assume 'CL-055-06' { in :>> profile = profile; }
        assume WstxProfileDocument::'CL-005-07' { in :>> profile = profile; }
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-055-001'> 'The CountryFile in use, and the DXCCEntity of a callsign' {
        subject profile : ProfileService;
        @CaseLevel { level = 1; }
        enum def CountryFileRequest { enum dxccEntity; enum nearest; }
        in saved : Boolean default false { ref varies :> profile.savedCountryFile; }
        in request : CountryFileRequest default CountryFileRequest::dxccEntity {
            ref onDXCCEntity :> profile.countryFile.lookUp;
            ref onNearest :> profile.countryFile.nearest; }
        enum def FileChange {
            enum none;
            enum replaced {
                doc /* Needs a cty.dat that comes into use while the station runs: one an
                     UpdateCountryFile fetched, or one another station of the shack saved. */ }
        }
        in fileChange : FileChange default FileChange::none {
            ref onFetch :> profile.context.updateCountryFile;
            ref onFollow :> profile.savedCountryFile; }
        objective { verify 'CL-055-03'; }
    }

    requirement <'CL-055-06'> 'The CountryFile fetched' {
        subject profile : ProfileService;
        doc /* On each UpdateCountryFile the profile MUST fetch the newest CountryFile, save
             the one it takes for the shack, and end with SavedSharedFiles or SaveFailed
             (SavedCountryFile).
             An UpdateCountryFile sends one CountryFileQuery; the profile sends none by itself.
             An answer with another status than 200, a redirect among them, fails with
             downloadFailed and the detail "status", one space and the status of the answer
             (status 404); an answer the station cannot take (a body that is not text of
             UTF-8 among them), a connection that fails, or no answer within
             CountryFileQuery::answerMaxSeconds, with downloadFailed and what failed.
             A text that does not read as a CountryFile (CL-055-03) fails with
             invalidCountryFile and its line, counted from 1.
             A text that reads is written to cty.dat, as profile.json is written, under the
             file's lock, and is the CountryFile in use from then on (CL-055-03); a file
             that cannot be written fails with storageUnavailable. A failed fetch leaves the
             saved file and the file in use as they are. */
        @FollowsSource {
            reference = "WSJT-X at the behaviour baseline: Download Latest CTY.dat in "
                + "Settings; the downloaded file in place of the installed one";
        }
        @DiffersFromSource {
            what = "WSJT-X at the behaviour baseline waits for the download of CTY.dat without "
                + "a limit; the profile waits at most CountryFileQuery::answerMaxSeconds, since "
                + "it carries out one command after the other and every save of a setting, "
                + "which must take effect (WstxRequirements::'FR-033'), waits behind the "
                + "fetch.";
        }
        @BuildStatus { build = ImplementationStatus::target; }
    }

    attribute def SavedCountryFile {
        doc /* The file in which the profile saves the CountryFile: cty.dat in the shack's
             folder (ShackFolder). A text is saved only when it reads as CountryFile. Without
             the file none is saved. It cannot be used when it is not text of UTF-8 or does not
             read as CountryFile (CL-055-03). */
        attribute format : CountryFile;
    }
}
