package WstxBand {
    private import WstxTerms::RFSignal;
    private import ScalarValues::*;
    private import WstxModeProcessing::OperatingMode;

    doc /* What the station exchanges with the stations on the DialFrequency: the messages on
         the air. The station has no wire to them: this interface is carried over the
         connections to the SoundDevice and to the radio. */

    item def Transmission :> RFSignal {
        doc /* is: The RFSignal one station puts on the air in one period: one message. */
        attribute messageText : String { doc /* The message, as a receiver shows it. */ }
        attribute operatingMode : OperatingMode;
        attribute periodStartUTCMs : Integer {
            doc /* The start of the period it is transmitted in. */ }
        attribute startMs : Integer {
            doc /* Its start against the start of its period. */ }
        attribute audioOffsetHz : Real {
            doc /* Where its lowest tone lies in the audio (WstxTerms::AudioOffset): the
                 TxOffset of the station that transmits it, a whole number of Hz; as a
                 receiver hears it, its MeasuredOffset, which has fractions of a Hz. */ }
        attribute snrDb : Real[0..1] {
            doc /* Its signal-to-noise ratio as heard, on the 2500 Hz scale of WSJT-X;
                 present in what a receiver hears, absent in what the station transmits. */ }
    }
    port def DialFrequencyHeardPort {
        doc /* Written from Rx control's side; an OtherStation on the DialFrequency uses the
             conjugate. */
        in item heard : Transmission;
    }
    interface def HeardOnDialFrequency {
        doc /* The messages the stations on the DialFrequency transmit, as Rx control hears
             them. */
        end rxControl : DialFrequencyHeardPort;
        end otherStation : ~DialFrequencyHeardPort;
    }
    port def DialFrequencyTransmittedPort {
        doc /* Written from Tx control's side; an OtherStation on the DialFrequency uses the
             conjugate. */
        out item transmitted : Transmission;
    }
    interface def TransmittedOnDialFrequency {
        doc /* The messages the station transmits, as the stations on the DialFrequency hear
             them. */
        end txControl : DialFrequencyTransmittedPort;
        end otherStation : ~DialFrequencyTransmittedPort;
    }
}
