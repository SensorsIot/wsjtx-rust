# Installing and starting wsjt-rust

If the program is not on your PC yet, begin with [Install a version](#install-a-version).

## Start the program

Open the Start menu and choose **wsjt-rust**. The program starts without a window of its own and opens its
page in a window of Microsoft Edge, or in your default browser where Edge cannot be started. It always starts
receiving only, with Auto and CQ off.

After a restart of the PC the program does not start by itself. Start it from the Start menu.

**At the first start** the page says that it found no settings and asks: "Create new settings?" Press
**Create new settings**. The settings open at the tab **Shack**:

1. Type your callsign in **Callsign** and press Enter. The program restarts itself, which takes a few seconds.
2. Type your locator in **Grid locator** and press Enter.

Then go on with [the radio](radio.md). The line "No log file · the shack log started empty" is normal at the
first start.

If you have settings in another folder already, press **Use another directory** instead, type its path and press
**Use this directory**. Then press **Stop server** and start the program again.

## Close the window, or stop the program

**Closing the window does not stop the program.** It goes on receiving, and with Auto on it goes on
transmitting. Choose **wsjt-rust** in the Start menu again, and the window is back.

**To stop the program,** press **Stop server** on the page and then **Yes**. Its windows on this PC close with
it; a page in a browser tab or on another device stays open. The program also stops in order when you log off
or shut the PC down. A setting that you typed without pressing Enter is lost.

## If the page does not open

A message on the PC says why. Only one wsjt-rust runs on a PC, whichever Windows user started it.

| Message | What to do |
| --- | --- |
| Page not opened · an address | No browser could be started. Open the address in a browser yourself. |
| Page not opened · the shack that runs gives no address | The program runs already but did not answer within 10 seconds. End it, if need be in the Task Manager, and start it again. |
| Page not served · a cause · an address | The program has ended. Either another program uses the address: end that one. Or the address, the origin or the certificate files are wrong: see [Other devices](other-devices.md#if-the-program-does-not-start-any-more). |
| Data folder not ready | The folder that the message names could not be created. Move away a file that stands in its place, or make sure that you may write in the folder above it. Then start again. |

## Before you transmit

**The output power.** On each band the radio transmits at the output power you entered for that band. A band
for which you entered none transmits at the radio's full power, 100 percent. The program sets this power at
the radio and sets it back when it is changed by hand there. If it cannot set the power of your radio, enter the
power you set at the radio yourself; otherwise the warning "Output power low" can stay on.

**If you use an amplifier,** enter the output power of your bands before you transmit: on the page under
**Levels**, in the field **Power** of each band.

**The audio drive.** If your radio reports its ALC, the program brings the audio drive in order by itself, from
one message to the next: each message goes out at one level. On a band you use for the first time this can take
three messages; **Set level** does it at once. If your radio reports no ALC, you set the audio drive yourself, in
the field **Drive** of each band.
At 0 dB the sound is played at full scale. Versions that played it at half scale were 6 dB lower at the same
number: after an update from one of them, set **Drive** 6 dB lower once on such a radio.

## What is on the PC

| Place | Contents |
| --- | --- |
| `%LOCALAPPDATA%\Programs\wsjt-rust` | The program, and in `previous` the version before it. |
| Start menu, **wsjt-rust** | The start of the program. |
| Windows settings, **Installed apps**, **wsjt-rust** | The version and the uninstall. |
| `%LOCALAPPDATA%\wsjt-rust` | The data folder: your settings, the log of each callsign, the place of the window, the folder `Logs`, and the certificate files `server.pem` and `server.key.pem` if you use [other devices](other-devices.md). |
| `%LOCALAPPDATA%\wsjt-rust\Install` | What the install keeps: `report.txt` of the last install, copies of your files, and files it set aside. |

`%LOCALAPPDATA%` is a hidden folder, so you do not see it when you look through your folders. To open the data
folder, press the Windows key and R, type `%LOCALAPPDATA%\wsjt-rust` and press Enter.

The log of a callsign is `wsjt-rust-shacklog-<callsign>.adi`, with "/" written as "_": Q1ABC/P has
`wsjt-rust-shacklog-Q1ABC_P.adi`. In `Logs`, the file `radio-link.log` has a line for each exchange with the
radio that failed.

The file `journal.log` in `Logs` is the journal. It tells what you or an agent asked for, what each station did,
and why: double-clicks, CQ, Auto and halts, whom Auto called, whom the program called by itself after
your CQ, each message sent and each one heard that was to your callsign, how each QSO ended, and why a
transmission did not go out. Each line has the time in UTC and the letter of the station, or "-" where it is about
the whole program. The lines of the last seven days are kept; older ones are removed. The journal stays on your
PC: the program sends it nowhere.

The journal also has a line for each break in the sound of a message you send:

| Line | Where to look |
| --- | --- |
| signal broken: in the program | At your PC: it was too busy to play the sound in time. |
| signal broken: reported by Windows | Between the PC and the radio: the USB cable, a hub, or radio frequency on the cable. |

You can name another folder for the settings and the logs of the callsigns under **Settings**, **Files**,
**Settings directory**. It counts from the next start on; the settings and the log of each callsign then stand
there. The folder `Logs`, with the journal, stays in the data folder.

The program needs no administrator rights and is installed for one user.

## Back up your settings and logs

Many backup programs leave hidden folders out. Make your own copy:

1. Press **Stop server**.
2. Open the data folder as above, and copy the whole folder to another disk.
3. If you named a settings directory, copy that folder too.
4. Start the program again.

To bring a copy back, stop the program, put the files back into the same folder, and start it. Never add or
replace files there while the program runs. If the copy holds `server.key.pem`, show it to nobody.

## Install a version

You need Windows 11, Git, Python 3.12, Rust with the MSVC build tools, and a clone of this repository. In
its folder, run this with the 40 digits of the commit you want; `git rev-parse origin/main` shows those of
the newest one:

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

The install ends with "not now" and closes nothing while a station transmits, tunes, has a QSO or has a
message to send. It does the same while a running program does not answer: close that program yourself,
then run the command again.

**On the station PC of this project** nobody runs the command: each finished version is installed there by
itself, by the same steps and with the same "not now". The window closes and comes back with the new version.
On every other PC a new version comes only when you run the command.

**Auto on does not hold an install up.** The install switches Auto on again at each station where it was
on, as soon as that station receives, also when the version before it comes back. A line for each of these
stations says that Auto is on again, or why not: then switch it on yourself. After every other start of
the program Auto is off.

**If the new version does not work,** the version before it comes back with your files as they were. What
the new version wrote is set aside, not deleted; the last line names the folder. If the last line also says
that the logs there hold QSOs that your logs lack, [import](log-and-spots.md#import-a-log) every log file in
that folder, `wsjt-rust-shacklog.adi` and each `wsjt-rust-shacklog-<callsign>.adi`. A QSO that your logs have
already is not added again.

**If an install was cut off,** for example by a power failure, run the same command again. It finishes the
install or brings the version before it back. It does not bring back the Auto that the cut-off install
switched off: switch it on yourself afterwards. If you have switched Auto on before you run the command
again, it can end with "not now" and name the station that has Auto on: switch Auto off there and run it
once more.

## Uninstall

Stop the program. In the Windows settings under **Installed apps**, choose **wsjt-rust** and
**Uninstall**. It removes the program, the version before it and both entries. The whole data folder stays,
with your settings and logs. The uninstall refuses while the program runs and while an install is unfinished.

## Go back to an earlier version

Before a new version first changes a file in an older form, it keeps a copy beside it, named by the number
of the form and a running number: `operating_strategies.json` of form 1 is kept as
`operating_strategies.form-1-1.json`, of form 2 as `operating_strategies.form-2-1.json`. An earlier version
refuses a file of a newer form. To go back:

1. Stop the program.
2. For each file with such a copy, move the present file to another folder. Give the copy of the form that
   the earlier version wrote the name without `.form-1-1`.
3. Install the earlier version.

Every change made after the copy stands only in the file you moved away.

**To a version with one log for all callsigns.** That version kept the log as `wsjt-rust-shacklog.adi`. The
first start of a version with a log for each callsign divided it and kept the old file as
`wsjt-rust-shacklog.aside-1.adi`, or with the next free number; there is no `.form-` copy of it. To go back:

1. Export the log once for each callsign: set the callsign, wait for the restart, then press **Export ADIF**
   under **Settings**, **Files**. An export holds only the log of the present callsign.
2. Stop the program. If a `wsjt-rust-shacklog.adi` stands there, move it to another folder: it holds QSOs
   that wait for a damaged log.
3. Rename the file that the first start kept, normally `wsjt-rust-shacklog.aside-1.adi`, to
   `wsjt-rust-shacklog.adi`. A file kept aside later holds only QSOs that had waited, and the earlier
   version refuses it.
4. Put the other files back by their copies as above, install the earlier version, and import every file
   you exported.

Leave the logs of the callsigns where they are: the earlier version does not read them. When the newer version
starts again, it divides `wsjt-rust-shacklog.adi` anew and adds no QSO twice.
