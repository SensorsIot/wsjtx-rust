package WstxTerms {
    private import ScalarValues::String;
    doc /* The terms of the product that are no element of one part: its action words, the
         things outside the product that the model only names, its kinds and its values. */

    comment transmit /* is: A station puts an RFSignal on the air. It happens on the air. */
    comment key /* is: The program switches the radio to transmit. It happens on the air. */
    comment receive /* is: The radio takes in what is on the air. It happens on the air. */
    comment decode /* is: The program finds the messages in received audio. Only of FT8 and FT4
        RFSignals; never the name of a thing. It happens on the air.
        not: [parse] */
    comment hear /* is: One station decodes a transmission of another. Used in both directions -
        OwnStation hears an OtherStation, and who hears OwnStation. It happens on the air. */
    comment CQ /* is: A transmission to no particular station that invites a QSO. It happens on
        the air. */
    comment call /* is: A station transmits a message addressed to one other station, to start a
        QSO with it. It happens on the air.
        not: [Callsign] */
    comment reply /* is: A station transmits the next message of a running QSO. It happens on
        the air.
        not: [Answer] */
    comment work /* is: To complete a QSO with a station. It happens on the air. */
    comment leave /* is: AutoOperation ends a QSO that the OtherStation does not continue. It
        happens on the air. */

    comment 'send' /* is: One part gives data to another part, or to another program. It
        happens between the parts of the program.
        not: [transmit] */
    comment parse /* is: To read the fields of a UDP packet or of a file. It happens between the
        parts of the program.
        not: [decode] */
    comment report /* is: A part gives its status. It happens between the parts of the
        program.
        limits: As a thing the word is only the SignalReport; the verb stays.
        not: [SignalReport] */
    comment save /* is: Write to disk. It survives a restart. It happens between the parts of
        the program. */
    comment hold /* is: Keep in memory. It is gone when the program ends. It happens between
        the parts of the program. */
    comment LogQSO /* To save a QSO that is QSOCompleted in the logbook. It happens between
        the parts of the program. */
    comment rank /* is: To put the DecodedMessages of a period in the order of their QSOValue.
        It happens between the parts of the program. */

    comment exchange /* limits: Never written alone - QSOExchange on the air, LinkExchange on
        the station link, CATExchange with the radio. */
    comment slot /* limits: Never written alone - MessageSlot for Tx1 to Tx6, FreeSlot in the
        audio. A slice of time is a Period. */
    comment mode /* limits: Alone only ADIF's field mode of a LogRecord, as the format writes
        it. The station's is the OperatingMode, a contest's class the ClassMode, the radio's
        the RadioMode. */
    comment record /* limits: Alone only a LogRecord. A decoded transmission is a
        DecodedMessage. */
    comment 'JSON key' /* is: The name of a member of a JSON object, such as profile_id.
        not: [key]
        source: RFC 8259, which names it the member's name */
    comment 'private key' /* is: The secret half of the key pair of a TLS certificate.
        not: [key]
        source: RFC 5958 */

    abstract part def Station {
        doc /* is: The equipment at one place that transmits and receives under one
             callsign.
             source: amateur radio usage; the ITU's Radio Regulations */
    }
    abstract part def Service {
        doc /* is: A part that does one function of OwnStation, by itself or through the parts
             inside it. */
    }
    abstract part def Adapter {
        doc /* is: A part that joins OwnStation to what lies outside its backend - the radio,
             the sound device, the browser clients, an agent - and passes on what it
             carries. */
    }

    abstract item def Request {
        doc /* is: One part asks another for something. Every request gets exactly one
             answer. */
    }
    abstract item def Directive {
        doc /* is: One part tells another to do something and gets no answer.
             not: [Request, RFSignal]
             source: ours */
    }
    abstract item def Command :> Request {
        doc /* is: A request to do something. It changes something. */
    }
    abstract item def Read :> Request {
        doc /* is: A request for what a part holds. It changes nothing. */
    }
    abstract item def Answer {
        doc /* is: What the part returns to one request - the result, a refusal or a
             failure.
             not: [reply] */
    }
    abstract item def Refusal :> Answer {
        doc /* is: The part did not do it, because a rule forbids it. Nothing has changed. It
             names the reason.
             not: [Failure] */
    }
    abstract item def Failure :> Answer {
        doc /* is: The part tried and could not, for example because the radio did not
             respond.
             not: [Refusal] */
    }
    abstract item def Status {
        doc /* is: What a part gives out, unasked, whenever what it holds changes.
             not: [state] */
    }

    abstract attribute def Config {
        doc /* is: The settings of a part that are saved in the profile. */
    }
    abstract item def Context {
        doc /* is: What a part must know of the rest of OwnStation; the Supervisor gives it. */
    }
    abstract attribute def Records {
        doc /* is: What a part wants saved from one StationRun to the next. */
    }
    abstract attribute def Limits {
        doc /* is: The bounds a part works within. */
    }

    abstract attribute def AudioOffset {
        doc /* is: A place in the audio, in Hz above the DialFrequency.
             limits: The decoder searches only the AudioOffsets inside the AudioRange.
             source: WSJT-X (audio frequency) */
    }
    abstract attribute def OperatorAlert {
        doc /* is: A sound or notice that tells the operator something he should know - a
             wanted station decoded, or a warning. */
    }

    attribute def Callsign :> String {
        doc /* is: The name under which a station is on the air, such as HB9BLA.
             source: the national authority, under the ITU's rules */
    }
    attribute def Grid :> String {
        doc /* is: Where a station is, as a Maidenhead locator, such as JN47.
             source: the Maidenhead locator system */
    }
    attribute def Prefix :> String {
        doc /* is: The start of a callsign, from which its DXCCEntity is found.
             source: the ITU's allocations */
    }
    attribute def DT {
        doc /* is: How far a received transmission starts off the nominal start of its
             period, in seconds.
             limits: The DT of a DecodedMessage, which the operator sees, is taken on
             StationTime; the clock takes it on the PCClock, without the ClockCorrection,
             so that the ClockCorrection never counts twice.
             source: WSJT-X, whose periods start on the PCClock */
    }
    attribute def SignalReport {
        doc /* is: The strength of a received transmission as the two stations of a QSO give
             it to each other.
             source: WSJT-X */
    }
    attribute def DialFrequency {
        doc /* is: What the radio is tuned to, in Hz.
             source: WSJT-X (dial frequency) */
    }
    attribute def TxOffset :> AudioOffset {
        doc /* is: Where OwnStation transmits.
             limits: Set by the operator or by AutoOperation. */
    }
    attribute def RxOffset :> AudioOffset {
        doc /* is: Where OwnStation listens for the station of its QSO.
             limits: Set by the operator or by AutoOperation. Picking a DecodedMessage sets it
             to that message's MeasuredOffset. */
    }
    attribute def MeasuredOffset :> AudioOffset {
        doc /* is: Where a transmission was found in the received audio.
             limits: Measured by the decoder. It equals the other station's own setting only
             if both radios are tuned exactly alike. */
    }
    part def OtherStation :> Station {
        doc /* is: A station that is not ours. OwnStation knows it only by its callsign and by
             what it receives from it.
             limits: No role names for it - not sender, caller, target or partner. The text
             says OtherStation and what it does.
             source: ours */
    }

    abstract attribute def Message {
        doc /* is: The content of one transmission.
             source: the FT8 and FT4 protocols */
    }
    abstract attribute def DebugLog {
        doc /* is: A file of diagnostic output. */
    }
    attribute def CQDirective :> String {
        doc /* is: The addition to a CQ that says whom it invites, such as DX or EU.
             source: WSJT-X (directed CQ) */
    }
    part def Operator {
        doc /* is: The person who operates the station.
             source: amateur radio usage */
    }
    part def SoundDevice {
        doc /* is: A sound card as the PC shows it.
             not: [radio] */
    }
    item def TransmissionAudio {
        doc /* is: The audio of one transmission, handed to the output to be played.
             limits: The audio of a Tune is one too. */
    }
    item def DecoderRun {
        doc /* is: One run of the decoder over the audio of a period. FT8 has three in a
             period. */
    }
    item def LinkExchange {
        doc /* is: One request with its answer on the station link. */
    }
    item def CATExchange {
        doc /* is: One CAT command with the radio's answer to it. */
    }
    attribute def ClassMode {
        doc /* is: The class of modes a contest counts by - CW, phone or digital.
             not: [OperatingMode] */
    }
    attribute def Multiplier {
        doc /* is: What a contest counts once and multiplies the points with - a DXCCEntity, a
             zone, a grid field, a state. A new Multiplier is one not yet worked in this
             contest.
             source: the rules of a contest */
    }
    attribute def ContestTimes {
        doc /* is: The time of a contest from its start to its end. */
    }
    attribute def WAEEntity {
        doc /* is: An entity of the WAE list that is no DXCCEntity of its own, such as Sicily
             or Shetland.
             source: the WAE country list of the DARC */
    }
    item def DefinitionFile {
        doc /* is: A file of the shack that the operator writes - the OperatingStrategies, the
             wanted list. */
    }
    item def DataFile {
        doc /* is: A file of the shack that is fetched from outside - the CountryFile, the
             Most Wanted list. */
    }
    part def TimeServer {
        doc /* is: A server on the internet that the PCClock is compared with. */
    }

    attribute def Period {
        doc /* is: The fixed slice of time in which a station either transmits or receives -
             15 seconds in FT8, 7.5 in FT4. It starts at fixed seconds of StationTime.
             limits: The word is only this transmit or receive period; the time of a contest
             is its ContestTimes.
             source: the FT8 and FT4 protocols; WSJT-X */
    }
    item def RFSignal {
        doc /* is: What a station puts on the air.
             not: [Directive]
             source: amateur radio usage */
    }
    attribute def UTC {
        doc /* is: Coordinated Universal Time. */
    }
    part def PCClock {
        doc /* is: The clock of the PC.
             not: [MonotonicClock] */
    }
    part def MonotonicClock {
        doc /* is: The counter of the PC that runs on at a steady rate from the PC's start
             and never jumps; it tells no time of day.
             not: [PCClock]
             source: Windows (QueryPerformanceCounter) */
    }
    attribute def ADIF {
        doc /* is: The standard for the fields of a QSO that is QSOLogged.
             source: adif.org */
    }
    attribute def ADIFBand :> String {
        doc /* is: An amateur band by its name in ADIF's Band enumeration, in lower case, such
             as 20m or 70cm.
             not: [Band]
             source: adif.org, the Band enumeration */
    }
}
