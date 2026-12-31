# The radio

You have [started the program](installing.md#start-the-program) and given your callsign and locator. Now it
needs your radio, its sound, and the power you want to use.

## At the radio

Switch the radio on and connect it to the PC with its USB cable. For the **Icom IC-7300**, set in its menu
under **SET**, **Connectors**:

| Setting | Value |
| --- | --- |
| CI-V USB Port | Unlink from [REMOTE] |
| CI-V USB Baud Rate | Auto |
| DATA MOD | USB |
| USB SEND | OFF |
| USB Keying (CW), USB Keying (RTTY) | OFF |

Set the **AGC** to SLOW. Leave the speech compressor, the noise blanker and the noise reduction off.

The program sets the frequency and the mode, USB with data (USB-D), itself. If you change them at the radio,
the program sets them back: choose the band or the frequency on the page.

## Choose the radio and its sound

Press **Settings** at the top of the page and choose the tab **Radio**.

1. In **Radio**, choose your model, for example "Icom IC-7300". You need not name a serial port or a speed:
   the program looks for the radio itself, which can take a little while.
2. Wait until **Soundcard input** and **Soundcard output** show the sound of the radio. The program chooses
   both itself once it has found the radio. The line "Radio not ready" then goes away.
3. Press **Close**.

You can switch the radio off and on at any time: once it has started up, the program usually finds it again
within about 20 seconds. You can also plug it into another USB socket at any time: the program finds it and its
sound again. A sound device that you choose yourself stays chosen as long as it is connected.

If a soundcard line stays empty or says "not present", the program cannot tell which sound is the radio's.
Choose it yourself, for the input and for the output: the IC-7300 is a "USB Audio CODEC". **Do not choose the
loudspeakers of the PC.** If the radio is not in the lists, connect it and press **Refresh**.

The page now shows the station with its waterfall. Choose the **Mode**, FT8 or FT4, and then the **Band**. The list shows
each band on which your radio can transmit with its usual frequency, for example "20m · 14.074 MHz" for FT8.
Frequencies you added or changed in **Settings** are there too. The DXpedition frequencies, such as
"20m · 14.090 MHz", are there only while the activity is **Hound**.

The field with **MHz** behind it shows the frequency of the radio. To go to any other, for example to a
DXpedition, type it there in MHz, such as `14.080`, and press Enter: the radio goes there, and the band follows
by itself. Esc, or leaving the field, brings back the frequency the radio has, and nothing is sent.

A frequency is refused, and the page says why, if

- the station could leave the amateur band there: the frequency and the whole audio range above it, about
  3.5 kHz, must lie inside one band. On 20 m, 14.346 MHz is taken and 14.349 MHz is not. Only a frequency
  that you added in **Settings** for this mode may lie nearer to the end of its band;
- your radio cannot transmit there;
- a QSO is active or the station transmits. While Auto is on, the field cannot be used.

When you change the mode or start the program again, the station goes back to the usual frequency of its band.

Within about half a minute, the stations heard
appear under Band Activity, if the band is open.

In the waterfall, each decoded signal carries the callsign of its station, in the colour of its row in Band Activity.
**Callsigns** in the corner of the waterfall switches them off and on.

Beside the frequency stands the button **ATT**, if your radio tells the program its attenuator. Press it to
switch the attenuator on, at the smallest step your radio has: the button is then filled and shows, for example,
"ATT 20 dB". Press it again to switch the attenuator off. The attenuator weakens every signal you receive: it helps
when very strong stations drown the others, and if you hear few stations, look whether you forgot to switch it off.
You can press the button at any time, also while Auto is on or during a QSO; during a transmission the program waits
for its end. If the radio does not switch, the page says so. The button also follows what you switch at the radio.

While a preamp is on, the page shows "P.AMP 1" or "P.AMP 2" there. A preamp strengthens the signals. You switch it at
the radio; the program only shows it.

If the line "Radio not ready" stays, it names the reason. At "no link to the radio", look whether another program
uses the radio, for example WSJT-X or a log program: only one can. The PC may also lack the USB driver, which
Icom offers for the IC-7300. At "the soundcard input is not open" or "the soundcard output is not
open", look in **Settings**, tab **Radio**, whether the radio's sound is chosen there.

## Set the output power

**Do this for each band before you first press Tune or call on it.**

1. Choose the band on the page.
2. Open **Settings**, tab **Radio**. Under **Levels** there is a line for the band.
3. In **Power**, type the output power in per cent of the radio's highest, and press Enter. 30 on a radio of
   100 W is about 30 W.

Use no more than your antenna, your licence and the path need. FT8 transmits half of the time without a pause.

**Tx Power (W)** in the station's own settings is something else: it is only written into the log.

## Set the level

**Tune and Set level transmit.** Connect an antenna for this band or a dummy load first, and listen
whether the frequency is free.

1. Press **Tune**. The radio sends a steady tone. The button shows the seconds left; press it again to end
   the tone sooner.
2. Look at **SWR**, **ALC** and **Po** at the top of the page. If the SWR is high, end the tone and put the
   antenna right.
3. Press **Settings** in the station's own row of buttons, and there **Set level**. The program sends the tone
   again, raises the sound to the radio until the power is reached or the ALC shows, and keeps the level it
   found for this band.

Do this once for each band. The program says when something is not right:

| Message | What to do |
| --- | --- |
| SWR high | Check the antenna and the tuner. |
| SWR fault · no transmission until a Tune tone runs clean | Put the antenna right, then press **Tune**. |
| Output power low | Check **DATA MOD** at the radio, and its USB MOD level. |
| Output power not reached at low ALC · audio drive held below the ALC limit | The radio gives less power than you set. Check the antenna and the tuner, then press **Set level** again. |
| ALC too high · audio drive lowered | Nothing: the program has lowered the sound. If it comes again, press **Set level**. |

Go on with [the first contact](first-qso.md).
