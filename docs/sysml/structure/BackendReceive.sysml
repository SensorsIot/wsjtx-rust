package WstxBackendReceive {
    private import WstxShack::Backend;
    private import WstxModeProcessing::OperatingMode;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementedIn;
    private import WstxCaseLevel::CaseLevel;
    private import WstxModelNotes::DesignGoal;

    requirement <'CL-003-11'> 'Live receive' {
        subject backend : Backend;
        doc /* While the station runs, the backend MUST decode the messages the stations on the
             DialFrequency transmit in the periods it does not transmit in, as far as it keeps
             up, send each decoded one, rank the DecodedMessages of each period under the
             active OperatingStrategy, send the band's spectrum rows and the stations it
             hears, and report whether Rx control is ready.
             Each decoded message is sent as a DecodedMessage on rxControl.decodedMessages, and
             lies in the PeriodSpan of its period whenever that view is sent with transmitted
             false.
             Each process it requires is started and ended with this receive, and works on the
             DecodedMessages, views, rows and stations heard of the receive stream of this
             StationRun.
             Ranking's RankedList of a period names the PeriodSpan of that period it ranks
             (WstxValueOrder::'CL-039-02'). */
        require WstxLiveReceive::'CL-007-01' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        require WstxLiveReceive::'CL-061-04' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        require WstxLiveReceive::'CL-007-13' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        require WstxSpectrum::'CL-006-03' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        require WstxValueOrder::'CL-039-02' {
            in :>> ranking = backend.operating.ranking; in :>> backend = backend; }
        require WstxLiveReceive::'CL-006-02' {
            in :>> rxControl = backend.rxControl; in :>> backend = backend; }
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn { module = "server/src/receive/live_receive.rs"; }
    }

    requirement <'CL-003-15'> 'Strong messages decoded as they were transmitted' {
        subject backend : Backend;
        doc /* The backend SHOULD send the strong messages of periods decoded whole, in the share
             that DecodeQuality sets, each with the text it was transmitted with, its period
             and a DT within its OperatingMode's tolerance (WstxDecode::DecodeQuality).
             The share is DecodeQuality::strongDecodedPct of the messages transmitted at its
             strong level; the text is Transmission::messageText as DecodedMessage::text; the DT
             differs from the true one by at most DecodeQuality::ft8DTToleranceS or
             ft4DTToleranceS.
             The true DT is the start of the message's RFSignal in the audio the station
             receives - the packets of a FlexRadio's connection, or the samples of the input
             AudioEndpoint - at their arrival times, against the nominal start of its period
             on StationTime. */
        @DesignGoal;
        @BuildStatus { build = ImplementationStatus::partial; }
        @ImplementedIn { module = "server/src/modes/decoder/mod.rs"; }
    }

    verification <'TC-003-004'> 'Message on the air to its DecodedMessage' {
        subject backend : Backend;
        @CaseLevel { level = 3; }
        in operatingMode : OperatingMode
            :> backend.rxControl.control.operatingMode.operatingMode default OperatingMode::ft8;
        objective { verify 'CL-003-11'; verify 'CL-003-15'; }
    }
}
