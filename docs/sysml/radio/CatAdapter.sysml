package WstxCatAdapter {
    private import ScalarValues::*;
    private import WstxRadioPart::CATAdapter;
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    requirement <'CL-008-16'> 'A serial port for one station, with its keying lines off' {
        subject catAdapter : CATAdapter;
        doc /* The CAT adapter MUST open the serial port radio control asks for for this
             station process alone, with the serial line of SerialLine and its keying lines
             off before the first byte, pass radio control's CATPackets out and the bytes that
             arrive in, and close it on request (WstxCat::SerialLine).
             An OpenRadio is answered with RadioOpened and the name Windows gives the port's
             device, or with AccessFailed: resourceInUse when another program has the port open;
             unavailable when the port is not present or cannot be opened. An OpenRadio of a
             number that two ports of the PC have fails with resourceInUse; one that no port
             has, with unavailable. These are checked in this order; the first that applies
             answers, and the order counts: the number (two ports, resourceInUse; no port,
             unavailable); the open of the port (another program has it open, resourceInUse; it
             cannot be opened otherwise, unavailable). A number that no port has and an open
             that fails cannot both apply, since no port means no open; a number that two
             ports have and an open that fails can both apply, and the first decides.
             SetRate sets the rate of the line. Each CATPacket is written to the port; the
             bytes that arrive are given as they arrive (ReceivedBytes), not cut into
             CATPackets.
             A CATPacket the port does not take whole is PortFailed with partialWrite; a port
             that is lost while open is PortFailed with unavailable.
             CloseRadio is answered with RadioClosed, or with CloseFailed when the port does
             not close; the radio then stays with this station. */
        @BuildStatus { build = ImplementationStatus::partial; }
    }

    verification <'TC-009-012'> 'A serial port for one station' {
        subject catAdapter : CATAdapter;
        @CaseLevel { level = 3; }
        objective { verify 'CL-008-16'; }
    }

    requirement <'CL-044-22'> 'The serial ports of the PC' {
        subject catAdapter : CATAdapter;
        doc /* The CAT adapter MUST answer every ReadPorts with the serial ports of the PC,
             each with its number, its device instance id, its friendly name, its USB vendor
             and product, its container and its USB hub, and open none for it.
             The container and the USB hub are read from the port's device node as
             PortEntry says; a value that cannot be read is absent.
             A port whose name the PC gives in two ways that differ, whose name is not COMn
             with n from 1 to 256, or whose instance id is empty, is left out. The ports are
             listed in the order of their numbers. Two ports with the same number are both
             listed.
             Ports that cannot be listed are answered with PortsUnreadable. */
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    verification <'TC-044-025'> 'The serial ports listed' {
        subject catAdapter : CATAdapter;
        @CaseLevel { level = 3; }
        objective { verify 'CL-044-22'; }
    }
}
