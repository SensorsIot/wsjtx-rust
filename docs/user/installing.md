# Installing and starting wsjt-rust

## Start and close the program

Open the Start menu and choose **wsjt-rust**. The program starts without a window of its own and opens
its page. It always starts receiving only, with Auto and CQ off.

After a restart of the PC the program does not start by itself. Start it from the Start menu.

Close it on its page. Its windows close with it. If you close only the browser, the program goes on:
choose **wsjt-rust** in the Start menu again, and its window is back.

## Before you transmit

**The output power.** On each band the radio transmits at the output power you entered for that band. A band
for which you entered none transmits at the radio's full power, 100 percent. The program sets this power at
the radio and sets it back when it is changed by hand there. If it cannot set the power of your radio, enter the
power you set at the radio yourself; otherwise the warning "Output power low" can stay on.

**If you use an amplifier,** enter the output power of your bands before you transmit: on the page under
**Levels**, in the field **Power** of each band.

**The audio drive.** If your radio reports its ALC, the program brings the audio drive in order by itself while
it transmits. If it reports none, you set the audio drive yourself, in the field **Drive** of each band.
At 0 dB the sound is played at full scale. Versions that played it at half scale were 6 dB lower at the same
number: after an update from one of them, set **Drive** 6 dB lower once on such a radio.

## What is on the PC

| Place | Contents |
| --- | --- |
| `%LOCALAPPDATA%\Programs\wsjt-rust` | The program, and in `previous` the version before it. |
| Start menu, **wsjt-rust** | The start of the program. |
| Windows settings, **Installed apps**, **wsjt-rust** | The version and the uninstall. |
| `%LOCALAPPDATA%\wsjt-rust` | Your settings, one log for each callsign, the place of the window, the folder `Logs` and the TLS files. If you named a settings directory, the settings and the logs stand there. |
| `%LOCALAPPDATA%\wsjt-rust\Install` | What the install keeps: `report.txt` of the last install, copies of your files, and files it set aside. |

The program needs no administrator rights and is installed for one user.

## Install a version

You need Windows 11, Git, Python 3.12, Rust with the MSVC build tools, and a clone of this repository. In
its folder, run this with the 40 digits of the commit you want:

```
python project-settings/tools/install.py install COMMIT
```

The program is built while the installed one goes on. Then the running program is closed, the new
version takes its place and starts. The last line says how it ended:

| Exit code | Meaning |
| --- | --- |
| 0 | The version is installed and answers. |
| 3 | Not now. The line names the reason and what runs now. Run the same command later: it goes on from there. |
| any other | It failed. The line names the reason and what runs now. |

The install ends with "not now" and closes nothing while a station has Auto on, transmits, tunes, has a
QSO or has a message to send. It does the same while a running program does not answer: close that program
yourself, then run the command again.

**If the new version does not work,** the version before it comes back with your files as they were. What
the new version wrote is set aside, not deleted; the last line names the folder. If the last line also says
that the logs there hold QSOs that your logs lack, import every log file in that folder,
`wsjt-rust-shacklog.adi` and each `wsjt-rust-shacklog-<callsign>.adi`, on the page of the program. A QSO that
your logs have already is not added again.

**If an install was cut off,** for example by a power failure, run the same command again. It finishes the
install or brings the version before it back.

## The first install after an earlier station

If the station "WSTX Rust" is on the PC, the first install closes it, switches its scheduled task off and
takes over its settings, its TLS files and its log. Its own files are only read and stay where they are.
The report `%LOCALAPPDATA%\wsjt-rust\Install\take-over.txt` lists what came over and what has no counterpart.
Later installs leave it as it is.
Choose your strategy once on the page of the program: which one was active is not known.

Nothing is taken over where your data folder already holds a file of the program.

If Windows refuses to switch the scheduled task off, nothing is changed. The last line then names one
command: run it once in a PowerShell window opened as administrator, and repeat the install.

## Reach the program from another device

The install proves only that this PC reaches the program. If another device does not, the Windows
firewall may hold it off. Run this once in a PowerShell window opened as administrator:

```
New-NetFirewallRule -DisplayName "wsjt-rust" -Direction Inbound -Action Allow -Profile Private -Program "$env:LOCALAPPDATA\Programs\wsjt-rust\wsjt-rust.exe"
```

The program uses TLS when `server.pem` and `server.key.pem` stand in `%LOCALAPPDATA%\wsjt-rust`.

## Uninstall

Close the program. In the Windows settings under **Installed apps**, choose **wsjt-rust** and
**Uninstall**. It removes the program, the version before it and both entries. Your settings, the logs of
all callsigns, `Logs`, the TLS files and the folder `Install` stay. The uninstall refuses while the program runs and
while an install is unfinished.
