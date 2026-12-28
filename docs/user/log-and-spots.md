# The log and spots

The program keeps one log for each callsign. All settings on this page are under **Settings**, in the tabs
**Files** and **PSK Reporter**.

## Import a log

You can bring in the contacts of another log program, so that the program knows whom you have worked.

**First look at the LoTW marks in the file.** This program [uploads](#lotw) every QSO that is not marked as sent
to LoTW. An imported QSO without a mark counts as not sent, so old QSOs that you sent from the other program,
for example Log4OM, go to LoTW **again**. To avoid that, export the file with the marks: each QSO that LoTW has
needs `<LOTW_QSL_SENT:1>Y`. You can open the file in Notepad and look. Do this before the import: a QSO that
is in your log already is not marked as sent by a second import.

1. In the other program, export the log as an ADIF file (`.adi`).
2. Open **Settings**, tab **Files**. At **Import a log**, choose that file.
3. Read the result. It looks like this:

   > Imported: 4 added · 0 present · 0 confirmed · 1 values corrected · 1 values left out

| Word | Meaning |
| --- | --- |
| added | QSOs that are new in your log. |
| present | QSOs that your log had already. They are not added again. |
| confirmed | QSOs that your log had, and that are now marked as confirmed. |
| values corrected | Single values that were written wrongly and could be repaired. |
| values left out | Single values that could not be used. The QSO itself is in the log. |

Below it stands a line for each corrected or left out value: the number of the QSO in the file, its callsign
and date, the field, and the reason. "Record 3 · Q1CCC · 20250104 · gridsquare: its value is not allowed · left
out" means that this QSO is in the log without its locator. If it matters, correct the value in the other
program.

If a QSO lacks its callsign, date, time or mode, or the file is cut off, the program refuses the whole file and
says why. Correct the file and import it again.

Imported QSOs are not passed on to other log programs.

**Export ADIF** gives you the log of the present callsign as a file, `wsjt-rust_log.adi`.

## Other log programs

The program tells other programs on your PC or in your network about each new QSO, for example Log4OM. It uses the
same messages as WSJT-X, over UDP.

1. Open **Settings**, tab **Files**, and look at **External logs**. A line for `127.0.0.1`, port `2237`, is there
   from the start. This is right for a log program on the same PC that expects WSJT-X.
2. If your log program listens at another address or port, change them in that line. For a second program,
   press **Add an external log** and give it another port.
3. In the log program, switch on the reception of WSJT-X messages at the same port.

"External log not reached" shows that a message could not be sent. **Log again** at the station gives the last
QSO to the log programs once more; it does not log it twice here.

## LoTW

The program uploads your QSOs to LoTW with TQSL, the program of the ARRL. TQSL must be installed on the shack's PC,
with the certificate of your callsign and a station location.

1. Open **Settings**, tab **Files**, and look at **Upload to LoTW**.
2. In **TQSL path**, type where TQSL stands, usually `C:\Program Files (x86)\TrustedQSL\tqsl.exe`.
3. Under **Station locations**, type your callsign and the name of the station location exactly as TQSL lists
   it. Press **Add**. Do this for each callsign you use.

**The upload runs when you press Stop server,** not after each QSO. All QSOs go that are not yet marked as
sent, of each callsign that has a station location. Stopping takes longer then. What LoTW took is marked as
sent. Everything else is tried again the next time you stop the program.

| Message | What it means |
| --- | --- |
| Not uploaded to LoTW · … · TQSL was not found | Correct the **TQSL path**. |
| Not uploaded to LoTW · … · another cause | The upload failed, perhaps for want of internet. It is tried again at the next stop. |
| TQSL cannot sign … QSOs of … | These QSOs do not fit your certificate or station location. **Settings**, **Files** lists them, and says what to check in TQSL. |
| No LoTW station location for … | This callsign has none in the settings, so its QSOs are not uploaded. |

LoTW needs time to confirm. To bring the confirmations into your log, download your report from the LoTW web site and
import it as above.

## PSK Reporter

PSK Reporter is a web site that collects who hears whom. Open **Settings**, tab **PSK Reporter**:

- **Use PSK Reporter spots:** the program reads where your signal is heard and uses it to choose stations.
  It is on from the start. Leave **Broker** empty.
- **Enable PSK Reporter Spotting:** the program sends the stations that you hear, with your callsign and locator,
  to the web site, where everybody can see them. It is off until you switch it on.

With the spots in use, the column **Heard** of Band Activity shows where you were heard on this band and in this
mode in the last ten minutes:

- **A ring:** a receiver near this station heard you, in the same grid square, such as JN37, or in one of the
  eight squares around it.
- **A filled disc:** this station itself heard you.

Point at the mark or tap it to see how many heard you, how strong, and how long ago. The mark is an aid only: a row
without one says nothing about its region, since not every station reports to PSK Reporter.
