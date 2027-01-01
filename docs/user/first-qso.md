# The first contact

[The radio](radio.md) receives, and the power and the level of the band are set. The top of the page must say
"synchronized": FT8 needs a right clock. If it does not, set the clock of the PC by the internet in the
Windows settings.

A contact, a QSO, can begin in three ways. The [rules of the QSO](../QSO%20rules.docx) say whom the program calls,
what it sends, when a QSO ends, what is logged and when your transmit frequency moves. In these points the program
does not follow them yet:

- **Transmit frequency:** A double-click can move it, also with Auto off. Auto can move it in a running QSO too, and
  can choose a new place although the present one is free. Auto leaves a place that is not free only when it decodes a
  signal too close to its own, and the new place need not be a free one.
- **Free and Shift-click:** They do not work while Auto is on.
- **Tx=Rx:** A double-click on the same station ends its hold. A CQ after the QSO does not end it, so Auto calls CQ at
  that place.

The [rules of the ranking](../Ranking%20rules.docx) say how the stations are ordered and which of them Auto may call.

The program writes a QSO into the log without a question. You then see "✓ Logged" with the callsign for a few
seconds. Where the rules give a QSO no second entry, you see, for example, "W9XYZ is in the log already".

## By hand: answer a station

1. Look at **Band Activity**. A message that begins with CQ is from a station that wants a contact.
2. Find a free place to transmit: green bars in the waterfall mark free places. Click one, and your
   transmit frequency goes there.
3. **Double-click** the station's line. The program calls it as soon as it is your turn. A QSO that was running
   ends.

A single click transmits nothing: it only takes the callsign as the DX call.

You switch **Leave when working another station** on or off in the strategies and contests on the Settings page. In
the strategy "Default" it is on.

The button **Tx=Rx**, between **Auto** and **Tune**, puts your transmit frequency where you listen (the Rx
offset). A transmission on the air stays where it is; the next one goes out at the new place. As a Hound, you still
answer where the Fox tells you to.

## Call CQ

Press **CQ**. The program calls; if a QSO is running, that QSO ends. **When a station answers, the program works
it by itself,** also when the answer comes right after the last call. Once nobody waits for an answer any more,
nothing more is sent by itself: press **CQ** again.

The button is filled as long as the program goes on calling CQ, also when Auto calls. To stop, press the filled
button: a transmission on the air runs to its end, and no further CQ goes out. When the last call begins, the
button is no longer filled; **Halt QSO** then still stops the program from answering who calls you, unless **Answer
callers** is set to "Always". While Auto is on, the button only shows the CQ.

## Stations that call you

Who calls you stands on top in **Band Activity**. He stays there until he gets an answer, also when you do not hear him
in later periods: a line at the left edge then marks his row. He leaves the top when he sends 73, when he turns to
another station, and when you change the band or the mode.

**Answer callers**, on the Settings page under **Operating**, says when the program answers them by itself while Auto
is off:

- **After a CQ:** only after you have called CQ, until nobody waits for an answer any more. It is set so at first.
- **Always:** also without a CQ. The program answers who calls you, one after the other, but calls nobody else and
  sends no CQ by itself. A running QSO is finished first. **Halt QSO** ends only the QSO: the next station that waits
  is then answered. To stop the answering, choose "After a CQ" and press **Halt QSO**, or press **Emergency halt**.

"Always" also holds after the program starts again: a station that calls you is then answered without a click of
yours.

A station that did not hear your last message and repeats its own is answered also when the QSO is in the log already.
A station whose last message to you is 73 needs no answer: a double-click on it starts nothing, and the page says so.

## Let Auto work

In **Strategy**, choose how the program selects stations. Then press **Auto**; the button now says **Auto on**. The
program chooses stations and works one after the other, without you.

Auto calls who calls you first, then stations that send CQ, then stations that end another contact if **Treat 73 as
CQ** is on or a contest is selected. It calls no station that the strategy does not count as new, that sends below **Minimum SNR** or whose CQ is
meant for others. A station whose contact is confirmed, or that Auto must not call for another of these reasons, is
grey in **Band Activity**; one worked and not confirmed yet is not. Point at a line to see the reason. A
double-click still calls it. With nobody to call, Auto calls CQ if **CQ when idle** is on, and else waits.

While Auto is on, **CQ**, **Tune**, **Set level** and the choice of band, mode and strategy are switched off. Switch Auto
off to use them.

After a double-click on a station, Auto goes on by itself.

Auto does not call a station on the ignore list, also when that station calls you. Each station letter has its own
list, which stays until you change it. While Auto is off, right-click a line in **Band Activity** to ignore its
callsign or its country, or to take it off the list again. The button **Ignored** opens the list; there you can
also type a callsign, a pattern such as `K1*`, or a country by its name in Band Activity.

A strategy holds on every band. On a band that does not count for the contest, Auto answers only who calls you. It
calls nobody else there and sends no CQ, and the page says so.

Press **Auto on** to switch it off. That does not break off the QSO that is running.

You are responsible for what your station sends. Stay near it, and follow the rules of your licence. Some
contests and awards do not allow automatic contacts.

## Choose the order of the stations

The program comes with three strategies:

| Strategy | Its order |
| --- | --- |
| Default | a new DXCC entity, then one new on this band, then a callsign new on this band, then the farther station, then the stronger signal |
| New DXCC on Band and Mode | a new DXCC entity, then one new on this band, then the rarer one, then the stronger signal |
| POTA/SOTA | a callsign new on this band, then a CQ for POTA or SOTA, then the stronger signal |

Each strategy and each contest has the field **Order** on the Settings page. Type the criteria there with a space
between them, the most important one first. Each can stand once. Where two stations are equal by the first one, the
next one decides, and at the end the one decoded first. With an empty **Order** the one decoded first comes first.

The criteria that look for something new also say whom Auto calls: a station for which none of them finds anything new
is not called. Without such a criterion, Auto does not call a station you have worked on this band in the present mode.

A contest comes with the order of its rules: first a new multiplier, where the contest has any, such as a grid field new
on this band, then the distance as the contest counts it for points, then the stronger signal. In a contest, Auto does
not call a station whose contact would be a duplicate.

| Type this | What comes first |
| --- | --- |
| `not_worked_before_dxcc_entity` | a new DXCC entity |
| `not_worked_before_continent` | a new continent |
| `not_worked_before_cq_zone` | a new CQ zone |
| `not_worked_before_itu_zone` | a new ITU zone |
| `not_worked_before_us_state` | a new US state |
| `not_worked_before_grid_field` | a new grid field, such as JN |
| `not_worked_before_grid` | a new grid square, such as JN47 |
| `not_worked_before_prefix` | a new prefix, such as DL1 |
| `not_worked_before_callsign` | a new callsign |
| `most_wanted` | the rarer DXCC entity, by Club Log's most-wanted list |
| `distance` | the farther station |
| `distance_steps3000_km`, `distance_steps500_km` | the farther station; those within the same 3000 km or 500 km are equal |
| `snr` | the stronger signal |
| `hears_us` | a station that hears you, by a PSK Reporter spot |
| `cq_directives` | a CQ for one of the words in **CQ directives**, such as POTA |
| `dxcc_entities` | a station of one of the **DXCC entities** |
| `states` | a station in one of the **States** |
| `region` | a station of the **Region**, such as DX |

The last four take what they look for from the field of the same name. While that field is empty, they change nothing.
They only order the stations: nobody is left out by them.

"New" means never worked. Add `_band` to a name that begins with `not_worked_before`, such as
`not_worked_before_grid_field_band`, for what is new on this band in the present mode, FT8 or FT4. In a contest the
mode does not count, and only the contacts of this contest since you selected it count as worked. A contact that is
not confirmed counts as worked too. What is not known of a station is not new.

Strategies and contests you have changed in an earlier version keep what they did as far as these criteria allow: what
left stations out before is now a criterion in their **Order**. Only Default, where you had left its **Order** as it
came, puts a new DXCC entity first, as in the table above.

## Stop

| Button | What it does |
| --- | --- |
| **Halt QSO** | A transmission on the air runs to its end. Auto stays on and goes on with another station. For 10 minutes, the halted station is called again only when it sends another message that needs an answer, or when you double-click it. The same holds for a station that the program has called in vain. |
| **Emergency halt** | Stops the transmission of every station **at once**, ends the QSOs and switches Auto off. |

After you press Emergency halt, nothing is sent until you press CQ or Tune, call a station or switch Auto on. Until
then, callers are not answered either, also with **Answer callers** set to "Always". If the program has stopped by
itself, for example because of the SWR, the page shows "Emergency halt" with the reason, and what clears it: a Tune.

To end the day, press **Stop server**: closing the window [does not stop the
program](installing.md#close-the-window-or-stop-the-program).

Go on with [the log and spots](log-and-spots.md).
