package WstxRadioProperties {
    private import ScalarValues::*;

    doc /* The radio as the station sees it: the properties the station reads from a
         radio or sets on it. Each is a value of the radio itself. How a value is written
         on the link to the radio is the link's (WstxCat::CAT). */

    part def Radio {
        doc /* is: The transceiver that a station transmits and receives with.
               limits: It is an outside thing: the station knows of it what the radio answers
                   and nothing else. Hamlib's "rig model" stays, as the name of an entry of
                   Hamlib's catalogue.
               source: ours */
    }

    enum def Sideband {
        doc /* The sideband of the voice RadioMode the station sets. */
        enum lsb;
        enum usb;
    }
    attribute def RadioMode {
        doc /* is: What the radio itself is set to, such as USB or USB with data: its
                   sideband or its own code with its filter, and its data with the filter of
                   its data.
               limits: Names of a setting with a choice (AutoMode, PttMode) stay.
               not: [OperatingMode, ClassMode]
               source: Hamlib */
        attribute sideband : Sideband[0..1] {
            doc /* Absent when the radio is in a RadioMode that is neither LSB nor USB. */ }
        attribute radioModeCode : String[0..1] {
            doc /* The radio's own code of such a RadioMode, two hexadecimal digits; absent
                 for LSB and USB. */ }
        attribute filterNumber : Integer {
            doc /* The filter of its sideband or its code, 1, 2 or 3. */ }
        attribute data : DataValue { doc /* Its data, on or off. */ }
    }
    attribute def DataValue {
        doc /* The data of a RadioMode: with it on, the transmit audio comes from the
             connector the radio's menu names for data. */
        attribute enabled : Boolean;
        attribute filterNumber : Integer {
            doc /* The filter of the data, which the radio reads and sets with the data: 1, 2
                 or 3 with the data on; 0 with it off. */ }
    }

    enum def AGC {
        doc /* The time constant of the receiver's automatic gain control. */
        enum fast;
        enum mid;
        enum slow;
    }
    enum def Setting {
        doc /* The menu items of an IC-7300 that the station sets and keeps.
             dataMod: the connector the transmit audio comes from with the data of the
             RadioMode on (MIC, ACC, MIC/ACC, USB, MIC/USB).
             civTransceive: whether the radio gives its changes on the link unasked.
             usbSend: the serial line that keys the transmitter (OFF, DTR, RTS).
             usbKeyingCw: the serial line that keys CW (OFF, DTR, RTS).
             usbKeyingRTTY: the serial line that keys RTTY (OFF, DTR, RTS). */
        enum dataMod;
        enum civTransceive;
        enum usbSend;
        enum usbKeyingCw;
        enum usbKeyingRTTY;
    }
}
