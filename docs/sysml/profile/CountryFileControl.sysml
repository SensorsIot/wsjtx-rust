package WstxCountryFileControl {
    private import WstxTerms::Callsign;
    private import WstxTerms::Prefix;
    private import WstxTerms::Status;
    private import WstxTerms::Answer;
    private import WstxTerms::Read;
    private import ScalarValues::*;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelNotes::FollowsSource;
    private import WstxProfileAccess::ProfileReadiness;

    doc /* What the askers of the CountryFile and the profile give each other. */

    attribute def CountryFile {
        doc /* is: The file that maps prefixes to DXCCEntities.
               source: its author, who names it so */
        attribute bundledVersion : String = "VER20250115" {
            doc /* The version of the file bundled with the station, cty.dat as WSJT-X at
                 0f7d592 ships it; the rules of the file stand in
                 WstxCountryFile::'CL-055-03'. */ }
    }
    item def DXCCEntityRequest :> Read {
        doc /* Resolve this callsign to its DXCCEntity. Answered by DXCCEntityAnswer. */
        attribute callsign : Callsign;
    }
    enum def CountryFileSource {
        doc /* Where the CountryFile in use comes from: bundled with the station, or downloaded. */
        enum bundled;
        enum downloaded;
    }
    item def CountryFileStatus :> Status {
        doc /* The CountryFile in use (WstxCountryFile::'CL-055-03'). */
        attribute source : CountryFileSource;
        attribute version : String[0..1] {
            doc /* The version entry of the file, VER and eight digits of a date; absent
                 when the file has none. */ }
        attribute dxccEntities : Integer { doc /* The number of DXCCEntities. */ }
        attribute dxccEntityNames : String[1..*] {
            doc /* The names of the DXCCEntities, as the file writes them. */ }
        attribute savedUnusable : Boolean {
            doc /* The shack's folder contains a cty.dat that does not read as a CountryFile;
                 the bundled file is in use. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    enum def Continent {
        doc /* The continents, by the abbreviations the CountryFile uses. */
        enum AF;
        enum AN;
        enum AS;
        enum EU;
        enum NA;
        enum OC;
        enum SA;
    }
    attribute def DXCCEntity {
        doc /* is: A place that counts as its own "country" for awards. Here it is the one a
                   callsign resolves to, with what the matching entry of the CountryFile says
                   for the callsign.
               limits: A station has one, found from its callsign through its prefix and the
                   CountryFile. No second word for "the entity of this station". Where WSJT-X
                   shows "country" on the screen, the screen keeps WSJT-X's word.
               source: the ARRL's DXCC list; ADIF gives each a number */
        attribute name : String { doc /* The name as the CountryFile writes it. */ }
        attribute shownName : String {
            doc /* The name for a display: 1 to 40 printable ASCII characters. */ }
        attribute primaryPrefix : Prefix;
        attribute continent : Continent;
        attribute cqZone : Integer { doc /* 0 to 40. */ }
        attribute ituZone : Integer { doc /* 0 to 90. */ }
        attribute latitude : Real { doc /* Degrees, positive north. */ }
        attribute longitude : Real { doc /* Degrees, positive east. */ }
        attribute dxccNumber : Integer[0..1] {
            doc /* The DXCCEntity's ADIF number (DXCCEntityNumbers); absent when the table contains
                 none for its name. */ }
    }
    attribute def DXCCEntityNumbers {
        doc /* The ADIF DXCC number of each DXCCEntity name, as the station bundles it
             (docs/sysml/data/entity-numbers.json: 349 pairs of name and number). It contains
             one row for each of the 346 DXCCEntities of the bundled cty.dat (VER20250115), with
             its number by AD1C's cty.csv (its third column). A DXCCEntity known only to the WAE
             list carries its DXCCEntity's number. Three rows more contain the names a newer
             cty.dat gives three of these DXCCEntities: Cabo Verde 409 (the bundled file's Cape
             Verde), Juan de Nova & Europa 124 (Juan de Nova, Europa), Tristan da Cunha &
             Gough Islands 274 (Tristan da Cunha & Gough). A name the table does not hold has
             no number. */
        @FollowsSource {
            reference = "AD1C's cty.csv of 2026-11, its third column (the ADIF DXCC number); "
                + "the bundled cty.dat VER20250115";
        }
        @BuildStatus { build = ImplementationStatus::partial; }
    }
    item def DXCCEntityAnswer :> Answer {
        ref item request : DXCCEntityRequest { doc /* The request it answers. */ }
        attribute dxccEntity : DXCCEntity[0..1] {
            doc /* Absent when the callsign has no DXCCEntity. */ }
    }
    item def NearestDXCCEntityRequest :> Read {
        doc /* Give the DXCCEntity of the CountryFile in use whose position is nearest to this
             point. Answered by NearestDXCCEntityAnswer. */
        attribute latitude : Real { doc /* Degrees, positive north. */ }
        attribute longitude : Real { doc /* Degrees, positive east. */ }
    }
    item def NearestDXCCEntityAnswer :> Answer {
        doc /* The answer to a NearestDXCCEntityRequest: the DXCCEntity found. */
        @BuildStatus { build = ImplementationStatus::partial; }
        ref item request : NearestDXCCEntityRequest { doc /* The request it answers. */ }
        attribute dxccEntity : DXCCEntity {
            doc /* The nearest DXCCEntity, with the zones, the continent and the position of its
                 DXCCEntity line. */ }
    }

    port def CountryFilePort {
        doc /* Written from the profile's side; each asker uses the conjugate, on a
             connection of its own. Each request is answered on the connection it came on,
             naming it, before the asker takes any other event. */
        in item lookUp : DXCCEntityRequest {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item dxccEntity : DXCCEntityAnswer;
        in item nearest : NearestDXCCEntityRequest;
        out item nearestDXCCEntity : NearestDXCCEntityAnswer;
        out item readiness : ProfileReadiness;
        out item fileStatus : CountryFileStatus {
            @BuildStatus { build = ImplementationStatus::partial; }
        }
    }
    interface def CountryFileLink {
        doc /* A function that needs the DXCCEntity of a callsign asks the profile, which holds the
             CountryFile. */
        end asker : ~CountryFilePort;
        end profile : CountryFilePort;
    }
}
