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
the program sets them back: choose the band on the page.

## Choose the radio and its sound

Press **Settings** at the top of the page and choose the tab **Radio**.

1. In **Radio**, choose your model, for example "Icom IC-7300". You need not name a serial port or a speed:
   the program looks for the radio itself, which can take a little while.
2. In **Soundcard input**, choose the sound that comes from the radio. The IC-7300 is a "USB Audio CODEC".
3. In **Soundcard output**, choose the same device. **Do not choose the loudspeakers of the PC.** Once the
   radio is found and its sound is open, the line "Radio not ready" goes away.
4. If the radio is not in these lists, connect it and press **Refresh**.
5. Press **Close**.

The page now shows the station with its waterfall. Choose the **Mode**, FT8 or FT4, and then the **Band**. Where
a band has several frequencies, the list shows each: the usual one for FT8 on 20 m is "20m · 14.074000 MHz".
Within about half a minute, the stations heard appear under Band Activity, if the band is open.

If the line "Radio not ready" stays, it names the reason. At "no link to the radio", look whether another program
uses the radio, for example WSJT-X or a log program: only one can. The PC may also lack the USB driver, which
Icom offers for the IC-7300. At "the soundcard input is not open", choose the sound again.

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
