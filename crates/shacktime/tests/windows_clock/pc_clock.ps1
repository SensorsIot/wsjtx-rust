# Windows' own answers about the PC's time of day, for the test of TC-043-005. It only reads the
# clock.
#
# READY, then for each line it is given the system time in 100 ns since the start of 1601 in UTC.
# It ends with its input.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class PcClock {
    [DllImport("kernel32.dll")]
    static extern void GetSystemTimePreciseAsFileTime(out long time);

    static void Say(string line) { Console.Out.WriteLine(line); Console.Out.Flush(); }

    public static void Run() {
        long time;
        Say("READY");
        while (Console.In.ReadLine() != null) {
            GetSystemTimePreciseAsFileTime(out time);
            Say(time.ToString());
        }
    }
}
'@
[PcClock]::Run()
