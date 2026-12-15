# Windows' own answers about the PC's clock, for the test of TC-043-005. It only reads the clock.
#
# READY, then for each line it is given one reading: the performance counter, its frequency in
# counts per second, and the system time in 100 ns since the start of 1601 in UTC, separated by
# blanks. It ends with its input.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class PcClock {
    [DllImport("kernel32.dll")]
    static extern bool QueryPerformanceCounter(out long count);
    [DllImport("kernel32.dll")]
    static extern bool QueryPerformanceFrequency(out long frequency);
    [DllImport("kernel32.dll")]
    static extern void GetSystemTimePreciseAsFileTime(out long time);

    static void Say(string line) { Console.Out.WriteLine(line); Console.Out.Flush(); }

    public static void Run() {
        long count, frequency, time;
        QueryPerformanceFrequency(out frequency);
        Say("READY");
        while (Console.In.ReadLine() != null) {
            QueryPerformanceCounter(out count);
            GetSystemTimePreciseAsFileTime(out time);
            Say(count + " " + frequency + " " + time);
        }
    }
}
'@
[PcClock]::Run()
