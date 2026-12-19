//! The CodeSeam to the serial ports of the PC ('CL-044-22').

/// WstxRadioController::SerialPortEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SerialPortEntry {
    /// name.
    pub name: String,
    /// number.
    pub number: i64,
    /// instanceId.
    pub instance_id: String,
    /// friendlyName.
    pub friendly_name: Option<String>,
    /// usbVendor.
    pub usb_vendor: Option<String>,
    /// usbProduct.
    pub usb_product: Option<String>,
    /// container.
    pub container: Option<String>,
    /// usbParent.
    pub usb_parent: Option<String>,
}

/// The serial ports could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SerialPortsUnreadable;

/// The list of the PC's serial ports. Reading it opens no port. No operation waits.
pub trait SerialPortsSeam: Send {
    /// Begins a reading. The radio controller begins one only when the one before has ended.
    fn begin_reading(&mut self);
    /// The end of the reading begun, given once; none while it runs.
    fn reading(&mut self) -> Option<Result<Vec<SerialPortEntry>, SerialPortsUnreadable>>;
}

/// The filler of SerialPortsSeam on a Windows PC.
pub struct WindowsSerialPorts {}

impl WindowsSerialPorts {
    /// It reads nothing before the first reading begins.
    #[allow(clippy::new_without_default)] // Its body is not built.
    pub fn new() -> Self {
        todo!()
    }
}

impl SerialPortsSeam for WindowsSerialPorts {
    fn begin_reading(&mut self) {
        todo!()
    }

    fn reading(&mut self) -> Option<Result<Vec<SerialPortEntry>, SerialPortsUnreadable>> {
        todo!()
    }
}
