//! The CodeSeam to the serial ports of the PC ('CL-044-22').

use std::sync::mpsc::{channel, Receiver, TryRecvError};

use crate::windows_serial_ports;

/// WsjtRustRadioController::SerialPortEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SerialPortEntry {
    /// name.
    pub name: String,
    /// number.
    pub number: i64,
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

/// One serial port as the PC names it, whatever its name: the part leaves out those that are not
/// COMn, numbers the others and puts them in order ('CL-044-22').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PcSerialPort {
    /// Its name.
    pub name: String,
    /// SerialPortEntry::friendlyName.
    pub friendly_name: Option<String>,
    /// SerialPortEntry::usbVendor.
    pub usb_vendor: Option<String>,
    /// SerialPortEntry::usbProduct.
    pub usb_product: Option<String>,
    /// SerialPortEntry::container.
    pub container: Option<String>,
    /// SerialPortEntry::usbParent.
    pub usb_parent: Option<String>,
}

/// The serial ports could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SerialPortsUnreadable;

/// CatLink::serialPorts of the ports the PC names.
pub(crate) fn entries(ports: Vec<PcSerialPort>) -> Vec<SerialPortEntry> {
    let mut entries: Vec<SerialPortEntry> = ports
        .into_iter()
        .filter_map(|port| {
            Some(SerialPortEntry {
                number: com_number(&port.name)?,
                name: port.name,
                friendly_name: port.friendly_name,
                usb_vendor: port.usb_vendor,
                usb_product: port.usb_product,
                container: port.container,
                usb_parent: port.usb_parent,
            })
        })
        .collect();
    entries.sort_by_key(|entry| entry.number);
    entries
}

/// The n of COMn, from 1 to 256.
fn com_number(name: &str) -> Option<i64> {
    let digits = name.strip_prefix("COM")?;
    if digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=256).contains(n))
}

/// The list of the PC's serial ports. Reading it opens no port. No operation waits.
pub trait SerialPortsSeam {
    /// Begins a reading. The radio controller begins one only when the one before has ended.
    fn begin_reading(&mut self);
    /// The end of the reading begun, given once; none while it runs. The ports come in any order.
    fn reading(&mut self) -> Option<Result<Vec<PcSerialPort>, SerialPortsUnreadable>>;
}

/// The filler of SerialPortsSeam on a Windows PC.
pub struct WindowsSerialPorts {
    reading: Option<Receiver<Result<Vec<PcSerialPort>, SerialPortsUnreadable>>>,
}

impl WindowsSerialPorts {
    /// It reads nothing before the first reading begins.
    #[allow(
        clippy::new_without_default,
        reason = "the frozen ModuleAPI offers `new` alone"
    )]
    pub fn new() -> Self {
        WindowsSerialPorts { reading: None }
    }
}

impl SerialPortsSeam for WindowsSerialPorts {
    fn begin_reading(&mut self) {
        let (ended, reading) = channel();
        self.reading = Some(reading);
        // Where no thread can begin, the sender is gone and the reading ends as unreadable.
        let _ = std::thread::Builder::new()
            .name("serial-ports".to_owned())
            .spawn(move || {
                // Nobody waits for it once the radio controller is gone.
                let _ = ended.send(windows_serial_ports::read());
            });
    }

    fn reading(&mut self) -> Option<Result<Vec<PcSerialPort>, SerialPortsUnreadable>> {
        let end = match self.reading.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(SerialPortsUnreadable),
            Ok(end) => end,
        };
        self.reading = None;
        Some(end)
    }
}

#[cfg(test)]
mod tests;
