# The first contact

[The radio](radio.md) receives, and the power and the level of the band are set. The top of the page must say
"synchronized": FT8 needs a right clock. If it does not, set the clock of the PC by the internet in the
Windows settings.

A contact, a QSO, can begin in three ways. Once it has begun, the program sends the right message after each
answer and writes the finished QSO into the log at once, without a question. You then see "✓ Logged" with the
callsign for a few seconds.

The log never gets the same station twice in a row on the same band and in the same mode. If you call the
station logged last again, the QSO is made, but there is no second entry: you then see, for example, "W9XYZ is in
the log already".

## By hand: answer a station

1. Look at **Band Activity**. A message that begins with CQ is from a station that wants a contact.
2. Find a free place to transmit: green bars in the waterfall mark free places. Click one, and your
   transmit frequency goes there.
3. **Double-click** the station's line. The program calls it as soon as it is your turn. A QSO that was running
   ends.

A single click transmits nothing: it only takes the callsign as the DX call. If the station does not answer, the
program calls it several times and then gives up. With the strategy "Default" it also gives up as soon as the
station begins a contact with somebody else; **Leave when working another station** in the strategies and
contests on the Settings page switches this on or off. You can double-click another one at any time.

The button **Tx=Rx**, between **Auto** and **Tune**, puts your transmit frequency where you listen (the Rx
offset). A transmission on the air stays where it is; the next one goes out at the new place. Your transmit
frequency stays there until the next station is called or you choose another place. As a Hound, you still answer
where the Fox tells you to. The button works at every time, also while Auto is on.

## Call CQ

Press **CQ**. The program calls; if a QSO is running, that QSO ends. **When a station answers, the program works
it by itself,** also when the answer comes right after the last call. If several stations answer, it works them
one after the other, in the order of the strategy or the contest, until nobody waits any more. If you double-click
a station, that one comes first. After that nothing more is sent by itself: press **CQ** again. If nobody answers,
the program stops after a number of calls.

The button is filled as long as the program goes on calling CQ, also when Auto calls. To stop, press the filled
button: a transmission on the air runs to its end, and no further CQ goes out. When the last call begins, the
button is no longer filled; **Halt QSO** then still stops the program from answering who calls you. While Auto is
on, the button only shows the CQ; **Halt QSO** ends it.

## Stations that call you

Who calls you stands on top in **Band Activity**. If several call, the strategy or the contest puts them in order, as
it does with all stations, and those on your wanted list come first. What a strategy or contest leaves out, such as
weak stations, stations worked before or a band, never leaves out a station that calls you; only your ignore list
does. He stays there until he gets an answer, also when you do not hear him in later periods: a line at the left
edge then marks his row. He leaves the top when he sends 73, when he turns to another station, and when you change the
band or the mode. Who calls you while no CQ runs waits for your double-click, unless [Auto](#let-auto-work) is on.

The last message of a station decides what it gets. If it did not hear your RR73 and repeats its report, it gets
RR73 again, also while the QSO is in the log already; that makes no second entry. If a station you are working sends
nothing new and somebody else waits, Auto calls the one who waits, and so does the program after your **CQ**. The first
one is answered as soon as it is heard again and its turn comes. A station whose last message to you is 73 needs no
answer: a double-click on it starts nothing, and the page says so.

## Let Auto work

In **Strategy**, choose how the program selects stations. Then press **Auto**; the button now says **Auto on**. The
program chooses stations and works one after the other, without you.

While Auto is on, **CQ**, **Tune**, **Set level** and the choice of band, mode and strategy are switched off. Switch Auto
off to use them. Auto also chooses where to transmit, and only **Tx=Rx** lets you put it elsewhere.

If you double-click a station while Auto is on, that station is called at once, also when a QSO is running. Auto then
goes on by itself.

On a band that the strategy or the contest does not name, Auto answers only who calls you. It calls nobody else
there and sends no CQ, and the page says so.

Press **Auto on** to switch it off. That does not break off the QSO that is running.

You are responsible for what your station sends. Stay near it, and follow the rules of your licence. Some
contests and awards do not allow automatic contacts.

## Stop

| Button | What it does |
| --- | --- |
| **Halt QSO** | Ends the QSO of this station. A transmission on the air runs to its end. Auto stays on and goes on with another station. The halted station is called again when it sends another message that needs an answer, when you double-click it, or when it calls after the time **Retry after minutes** of the strategy or contest. The same holds for a station the program gave up. |
| **Emergency halt** | Stops the transmission of every station **at once**, ends the QSOs and switches Auto off. |

After you press Emergency halt, nothing is sent until you press CQ or Tune, call a station or switch Auto on. If the
program has stopped by itself, for example because of the SWR, the page shows "Emergency halt" with the reason,
and what clears it: a Tune.

To end the day, press **Stop server**: closing the window [does not stop the
program](installing.md#close-the-window-or-stop-the-program).

Go on with [the log and spots](log-and-spots.md).
