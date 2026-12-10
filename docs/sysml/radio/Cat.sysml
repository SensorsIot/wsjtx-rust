package WstxCat {
    private import ScalarValues::*;
    private import WstxModelNotes::FollowsSource;

    doc /* The serial link between the CAT adapter and a radio, and the CATPackets
         on it. */

    item def CATPacket {
        doc /* One packet of the radio's CAT protocol, as the radio's source defines it. It
             carries a command to the radio or the radio's answer, one half of a CATExchange,
             and is no item between two parts of the product: it has no kind of its own. */
        attribute bytes : Integer[1..*] ordered {
            doc /* Its bytes, each 0 to 255. */ }
    }
    attribute def SerialLine {
        doc /* How the adapter sets the serial port. Eight data bits, no parity, one stop
             bit, no handshake. The lines DTR and RTS are switched off before the first
             byte and stay off, because a radio may key its transmitter from either.
             The port is opened for this station alone; a port another program has open
             cannot be opened.
             Opening a port can raise a line for a moment before it is switched off.
             The rates the adapter sets are 4800, 9600, 19200, 38400, 57600 and 115200
             bits per second. */
    }

    port def CATPort {
        doc /* Written from the CAT adapter's side; the radio uses the conjugate. The
             adapter gives radio control what arrives as it arrives, not cut into CATPackets
             (WstxRadioControl::ReceivedBytes). */
        out item sent : CATPacket;
        in item received : CATPacket;
    }
    interface def CAT {
        doc /* The CAT adapter and the radio's serial link. The CATPackets, the commands
             in them and the codes of their values are the radio's source's. Which commands
             the station sends is radio control's choice (WstxCatControl::'CL-008-06',
             WstxKeying::Keying). */
        @FollowsSource {
            reference = "the CAT protocol of the radio, as its catalogue entry names its "
                + "source (WstxRadioControl::RigModel): for icom.ic7300 the Icom IC-7300 "
                + "Full Manual A7292-4EX-12a, section 19, CI-V command table";
        }
        end catAdapter : CATPort;
        end radio : ~CATPort;
    }
}
