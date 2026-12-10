package WstxUnits {
    doc /* The units a value of the model may carry in its name. A value with a unit ends its
         name in one member of UnitSuffix and is written as a number in that unit. */

    enum def UnitSuffix {
        doc /* Hz: hertz. Ms: milliseconds. Seconds: seconds. Bytes: bytes. MiB: mebibytes,
             1,048,576 bytes. Db: decibels. Dbfs: decibels against full scale; a sine at
             full scale has 0 dBFS. Frames: audio sample frames at the rate of the audio
             stream. Pct: percent. Ppm: parts per million. Ns: nanoseconds. Bits: bits.
             X10: ten times a ratio. */
        enum Hz;
        enum Ms;
        enum Seconds;
        enum Bytes;
        enum MiB;
        enum Db;
        enum Dbfs;
        enum Frames;
        enum Pct;
        enum Ppm;
        enum Ns;
        enum Bits;
        enum X10;
    }
}
