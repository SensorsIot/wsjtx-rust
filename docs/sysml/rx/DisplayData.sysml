package WstxDisplayData {
    private import ScalarValues::*;
    private import WstxDecodedMessages::SourceIdentity;
    private import WstxReceiveControl::ReceiveReadiness;
    private import WstxModelBindings::BuildStatus;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxAudioStreams::UTCText;

    doc /* The spectrum rows Rx control makes from the receive stream: a thin row for
         each second and a detailed row for each fifth of a second. A row is for
         display; a consumer may leave rows out. */

    item def SpectrumRow {
        doc /* The thin row: 128 levels over 0 to 3000 Hz for one second of samples. */
        attribute identity : SourceIdentity;
        attribute sequence : Integer;
        attribute firstFrame : Integer { doc /* The first sample of the row. */ }
        attribute endFrame : Integer {
            doc /* The sample after the last one of the row. */ }
        attribute levels : Integer[128] {
            doc /* Each from 0 to 120: the level in dB above -120 dBFS, where 0 dBFS is a
                 sine of full scale centred on the bin. Level g is the highest of the bins
                 of a transform of 2048 samples of the stream centred at b times
                 12000 / 2048 Hz, for b from 4g to 4g + 3. */ }
        attribute tx : Boolean {
            doc /* True for a row that CL-061-04 marks as transmitted. */ }
        assert constraint interval {
            sequence >= 0 and firstFrame == 12000 * sequence
            and endFrame == firstFrame + 12000
        }
    }
    item def DetailedSpectrumRow {
        doc /* The detailed row: 1024 levels over 0 to 3000 Hz for 0.2 s of samples. */
        attribute identity : SourceIdentity;
        attribute sequence : Integer;
        attribute firstFrame : Integer;
        attribute endFrame : Integer { doc /* As in SpectrumRow. */ }
        attribute levels : Integer[1024] {
            doc /* Each as in SpectrumRow. Level k is the bin of a transform of 4096
                 samples of the stream centred at k times 12000 / 4096 Hz. */ }
        attribute tx : Boolean { doc /* As in SpectrumRow. */ }
        attribute periodStartUTC : UTCText {
            doc /* The start of the period of the OperatingMode that the StationTime
                 (CL-007-01) of the row's middle sample, (firstFrame + endFrame) / 2, lies
                 in. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        assert constraint interval {
            sequence >= 0 and firstFrame == 2400 * sequence
            and endFrame == firstFrame + 2400
        }
    }

    port def DisplayDataPort {
        doc /* Written from Rx control's side. */
        out item readiness : ReceiveReadiness {
            doc /* Whether Rx control is ready. */
            @BuildStatus { build = ImplementationStatus::partial; }
        }
        out item spectrum : SpectrumRow;
        out item detailedSpectrum : DetailedSpectrumRow;
    }
    interface def DisplayData {
        doc /* The spectrum rows from Rx control to a consumer. */
        end rxControl : DisplayDataPort;
        end consumer : ~DisplayDataPort;
    }
}
