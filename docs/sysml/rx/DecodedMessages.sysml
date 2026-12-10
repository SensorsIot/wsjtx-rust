package WstxDecodedMessages {
    private import ScalarValues::*;
    private import WstxModeProcessing::ProcessingResult;
    private import WstxReceiveControl::ReceiveReadiness;
    private import WstxAudioStreams::UTCText;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;

    doc /* What Rx control publishes from the transmissions it has decoded: one DecodedMessage for
         each transmission, and one view for the DecodedMessages of each period. */

    item def DecodedMessage :> ProcessingResult {
        doc /* is: What OwnStation gets of one transmission of an OtherStation - its message,
             with its period, DT, SignalReport and MeasuredOffset. Here it is the
             DecodedMessage as Rx control publishes it: what the operatingModes part decoded, with
             its source and its number (CL-007-01). */
        attribute source : SourceIdentity {
            doc /* The source the DecodedMessage belongs to. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        attribute sequence : Integer {
            doc /* The number of the DecodedMessage: 0 for the first DecodedMessage of a source, one
                 higher for each DecodedMessage after it. */ }
        attribute periodStartUTC : UTCText {
            doc /* The start of the period of the DecoderRun that found the DecodedMessage. */ }
        assert constraint boundedDecodedMessage {
            sequence >= 0
        }
    }

    attribute def SourceIdentity {
        doc /* The source something published by Rx control belongs to: the current epoch
             of the receive stream in the current OperatingMode. A consumer drops what belongs to
             another source than the current one; the source id alone tells it which. */
        @BuildStatus { build = ImplementationStatus::partial; }
        attribute sourceId : String {
            doc /* A lowercase UUID of version 4 as text of 36 characters, hexadecimal
                 digits in groups of 8, 4, 4, 4 and 12. It differs from every source id
                 given before, also in an earlier StationRun, and a consumer
                 compares it only for equality. */ }
    }

    item def PeriodSpan {
        doc /* Which DecodedMessages are those of one period. A consumer that shows one
             period shows the DecodedMessages from firstSequence up to, and not including,
             nextSequence. */
        attribute id : Integer {
            doc /* 1 for the first view of a source, one higher for each view after it. An
                 id is never reused within a source. A period has at most one view. */ }
        attribute source : SourceIdentity {
            doc /* The source whose DecodedMessages the view spans. */ }
        attribute firstSequence : Integer;
        attribute nextSequence : Integer;
        attribute periodStartUTC : UTCText { doc /* The start of the period. */ }
        attribute complete : Boolean {
            doc /* Whether the decoding of the period came to its end (CL-007-01). */ }
        attribute transmitted : Boolean {
            doc /* Whether the period is a transmit period (CL-061-04). */ }
        attribute decodedLate : Boolean {
            doc /* Whether the period was decoded too late to act on in the next period
                 (WstxLiveReceive::'CL-007-14'); false for a transmit period. */ }
        assert constraint ordered { id >= 1 and firstSequence <= nextSequence }
    }

    port def DecodedMessagesPort {
        doc /* Written from Rx control's side; a consumer uses the conjugate. */
        out item readiness : ReceiveReadiness {
            doc /* Whether Rx control is ready. */ }
        out item decodedMessage : DecodedMessage;
        out item periodSpan : PeriodSpan;
    }
    interface def DecodedMessages {
        doc /* The DecodedMessages and the view of each period, from Rx control to a
             consumer. */
        end rxControl : DecodedMessagesPort;
        end consumer : ~DecodedMessagesPort;
    }
}
