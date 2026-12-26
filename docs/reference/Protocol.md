# The FT8 and FT4 protocol, as WSJT-X does it

The model does not restate the protocol. It points to WSJT-X and states only what another part
of the product or the operator relies on. This description is what a coder builds and repairs
the encoder, the decoder and the decode schedule from, without reading WSJT-X's source.

**The authority** is WSJT-X's source at commit `0f7d5928449ec747c3d1f6da1306f8c94404c3a9`
(3.3.0-beta4). Where this description and that source differ, the source holds, and the
description is corrected. Every section names the file and the routine it was written from.

**The parts**

| Part | From | To |
|---|---|---|
| 1. The message | a message's text | its 77 bits, and back; the hashed calls |
| 2. The signal | the 77 bits | the tones and the audio of a transmission, and its place in the period |
| 3. Decoding | the audio of a period | the messages in it, as WSJT-X finds them, and when WSJT-X decodes |

The seam between the parts is the 77 bits: bit 1 is the first and the most significant, as
WSJT-X writes them as a string of 77 characters `0` and `1`.

**What is the protocol and what is WSJT-X's choice.** Parts 1 and 2 are the protocol: every
station must do the same, bit for bit. Each part marks the few places where WSJT-X chooses
(for example the sample rate). Part 3 is WSJT-X's way of decoding and its schedule; the product
copies both.

**The proof.** The comparison is with WSJT-X's own output:

- The same message gives the same 77 bits, the same checksum, the same codeword and the same
  tones as WSJT-X's `ft8code` and `ft4sim`. The vectors are `fixtures/transmit/ft8code-vectors.json`
  and `fixtures/transmit/ft4/ft4sim-vectors.json` in the product's repository. Parts 1 and 2
  were tested this way: a reader who had only these two parts and the tables wrote a packer, an
  unpacker and an encoder, and they gave every value of every vector that can be encoded (118
  for FT8, 117 for FT4).
- The same 77 bits unpack to the same text.
- A decoder is compared with WSJT-X's `jt9` on the same audio (section 3.7). Part 3 cannot be
  proven by vectors; 133 of its statements were held against the source.

**The tables** that are too large to print are named where they are used: the generator and
the parity checks of the code, the ARRL and RAC sections, the states and provinces. The pinned
copies are in `fixtures/decoder/protocol-data/` of the product's repository.

**Out of scope:** WSJT-X's other modes, its user interface, the multi-signal Fox transmission
and SuperFox, and its multithreaded FT8 decoder, which is off by default.

## 1. The message: a text and its 77 bits

This part says how a message text becomes 77 bits (the **packer**) and how 77 bits become a
text again (the **unpacker**), for FT8 and FT4. It also says how calls are hashed.

**Versions.** The code described is WSJT-X at commit `0f7d5928` ("Cut 3.3.0-beta4 from develop").
WSJT-X's vectors used in the examples were made with the programs of 3.3.0-beta5 (revision
`d89fe3`); the FT8 vector file records that the 3.3.0-beta4 `ft8code` gave the same output for every
message. The pinned tables (1.2) were taken from the 3.3.0-beta5 source; they are equal to the
tables at commit `0f7d5928`.

**Source files.** The packer and unpacker are split over three Fortran modules. All three are
compiled into WSJT-X (`CMake/Sources.cmake`, list `wsjt_FSRCS`):

| File | What it holds |
|---|---|
| `lib/77bit/packjt77_schema.f90` | the bit layout of each message type, writing and reading of fields |
| `lib/77bit/packjt77_grammar.f90` | the text parsers, the tables, grids, reports |
| `lib/77bit/packjt77.f90` | the order of the packer, the call field, free text, hashes, the unpacker |

FT8 packs a message in `lib/ft8/genft8.f90`, FT4 in `lib/ft4/genft4.f90`. Both run the packer
and then the unpacker on the bits, to get the text that WSJT-X shows as sent. The decoders run the
unpacker on received bits (`lib/ft8/ft8b.f90`, `lib/ft4_decode.f90`). Below, "transmit" means the
unpacker run by `genft8` or `genft4` (`nrx=0` in the code), "receive" means the unpacker run by a
decoder (`nrx=1`).

**Notation.** `a div b` is integer division rounded down, `a mod b` is the remainder. Bit positions
and positions in a text are counted from 1. A character's value in an alphabet is its position
counted from 0.

Each statement is marked where it matters:

- **Protocol**: every station must do it the same, or the other station gets a different
  message. This is the bit layout, the codings, the alphabets, the tables and the hash function.
- **WSJT-X's choice**: another program may do it differently and still work. This is the order in
  which the packer tries the text forms, its round-trip check, its truncation of free text, the
  hash tables and how the unpacker shows values that the packer never makes. A program that
  must give WSJT-X's bits for the same text must follow these choices too.

FT8 DXpedition mode with several signals at once (the multi-signal Fox transmission) and SuperFox
are out of scope; only the message type 0.1 is described.

### 1.1 The 77 bits and the message types

Source: `packjt77_schema.f90` (the `PACK77_SCHEMA_*` constants and `decode_pack77_tag`).

The 77 bits are numbered 1 to 77. Bit 1 is sent first. Each field is an unsigned integer at a
fixed place; its first bit is its most significant bit.

- **i3** is bits 75–77. It is the message type.
- **n3** is bits 72–74 when i3 = 0. It is the subtype. A type is named `i3.n3` (for example `0.5`).
  When i3 is not 0, bits 72–74 belong to the fields of the type, and the type is named `i3.`
  (for example `1.`).

The types (**Protocol**). Most field names here are short names: a letter for the kind and the
width. The schema names the same fields n28a and n28b (c28), igrid4 (g15), n10, n12, n22 (h10,
h12, h22), n5 (r5), n58 (c58), text_bits (f71), ntel1..ntel3 (t23, t24, t24), irpt (r3), nexch
(s13), iserial (s11) and igrid6 (g25); ir, ipa, ipb, itu, intx, nclass, isec, iflip, nrpt and icq
have the same names.

| Type | Name | Fields in order: name, width, (bit positions) |
|---|---|---|
| 0.0 | Free text | f71 (1–71), n3=000, i3=000 |
| 0.1 | DXpedition | c28 (1–28), c28 (29–56), h10 (57–66), r5 (67–71), n3=001, i3=000 |
| 0.2 | reserved | — |
| 0.3 | ARRL Field Day, 1–16 transmitters | c28 (1–28), c28 (29–56), ir 1 (57), intx 4 (58–61), nclass 3 (62–64), isec 7 (65–71), n3=011, i3=000 |
| 0.4 | ARRL Field Day, 17–32 transmitters | as 0.3, n3=100 |
| 0.5 | Telemetry | t23 (1–23), t24 (24–47), t24 (48–71), n3=101, i3=000 |
| 0.6 | WSPR-style | three layouts, see 1.5.9 |
| 0.7 | reserved | — |
| 1. | Standard | c28 (1–28), ipa 1 (29), c28 (30–57), ipb 1 (58), ir 1 (59), g15 (60–74), i3=001 |
| 2. | EU VHF, `/P` | as type 1, i3=010 |
| 3. | ARRL RTTY Roundup | itu 1 (1), c28 (2–29), c28 (30–57), ir 1 (58), r3 (59–61), s13 (62–74), i3=011 |
| 4. | One nonstandard call | h12 (1–12), c58 (13–70), iflip 1 (71), nrpt 2 (72–73), icq 1 (74), i3=100 |
| 5. | EU VHF, hashed calls | h12 (1–12), h22 (13–34), ir 1 (35), r3 (36–38), s11 (39–49), g25 (50–74), i3=101 |
| 6. | reserved | — |
| 7. | reserved | — |

The fields: c28 a call field (1.3), g15 a grid or report (1.4.1), f71 free text (1.4.2), c58 a
nonstandard call (1.4.3), h10, h12, h22 hashes of a call (1.6), t telemetry (1.5.8); the others
are explained with their type in 1.5. The unpacker rejects the reserved types (1.7).

`lib/77bit/77bit.txt` gives the same widths. It names 0.6 "WSPR-LF (?)"; the code packs and
unpacks three WSPR layouts (1.5.9). `lib/77bit/msgtypes.txt` gives type 4 as "13 58 1 2" and lists a
type 0.2; the code has no 0.2 and uses 12 bits for the hash in type 4.

### 1.2 Alphabets and tables

Source: `packjt77_grammar.f90` (`PACK77_BASE38`, `PACK77_ARRL_SECTIONS`, `PACK77_RTTY_MULTIPLIERS`),
`packjt77.f90` (alphabets in `pack28_core`, `packtext77`).

**Protocol.**

```
A37  " 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"     37 characters, blank = 0
A36  "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"      36 characters
A10  "0123456789"                                10 characters
A27  " ABCDEFGHIJKLMNOPQRSTUVWXYZ"               27 characters, blank = 0
A38  " 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ/"    38 characters, blank = 0
A42  " 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ+-./?" 42 characters, blank = 0
HEX  "0123456789ABCDEF"
```

Two tables are not copied here:

- **ARRL/RAC sections** (types 0.3, 0.4): 86 entries. Pinned copy:
  `fixtures/decoder/protocol-data/arrl_rac_sections.json`, a JSON array of 86 strings in table
  order. The number of a section, isec, is its position counted from 1 (`AB` = 1, `EMA` = 11,
  `NB` = 86). The file `lib/77bit/arrl_sec.txt` is an older list (it has `GTA`, `MAR`, `NT` and
  lacks `DX`, `PE`, `NB`); the code does not read it.
- **RTTY multipliers** (type 3): 171 entries. Pinned copy:
  `fixtures/decoder/protocol-data/states_provinces.json`, same format. Entries 1–72 are US states,
  Canadian provinces and other names (`AL` = 1, `ON` = 54, `PEI` = 64, `ZL` = 72); entries 73–171
  are `X01` to `X99`.

### 1.3 The call field c28

Source: `packjt77.f90` (`pack28_core`, `lower_c28_slot`, `unpack28_core`, `callok`),
`packjt77_grammar.f90` (`pack77_c28_standard_shape`, `pack77_type12_standard_call`, the constants
`PACK77_NTOKENS` = 2063592 and `PACK77_MAX22` = 4194304).

#### 1.3.1 Standard call

**Protocol.** A **standard call** is a text that fulfils all of these:

1. It has 3 to 6 characters, each a letter A–Z or a digit 0–9.
2. Its last digit (the call-area digit) stands at position 2 or 3.
3. The characters before the call-area digit contain at least one letter.
4. After the call-area digit come 1 to 3 letters and nothing else.
5. It does not begin with `Q`.

Examples of standard calls: `K1ABC`, `W9XYZ`, `HB9BLA`, `2E0ABC`, `4X1AB`, `9A1A`, `A1B`, `K1A`.
Not standard: `PJ4/K1ABC` (slash), `YW18FIFA` (8 characters, last digit at position 4), `AB1` (no
letter after the digit), `Q1ABC` (begins with Q).

The unpacker uses exactly these five rules. **The packer's parsers are wider in rule 4:** they
allow 0 to 3 letters after the call-area digit. So for the packer `AB1` is a standard call: it is
coded as a standard call in a c28 field, it is never hashed, and type 4 does not accept it as a
nonstandard call. The message is then rejected by the round-trip check (1.8.3), because the
unpacker does not accept `AB1`. The effect is that no packed message carries such a call; a text
with one is packed as free text if it can be (vector `CQ AB1 FN42` → 0.0) and else cannot be
encoded (`<W9XYZ> AB1`).

A text that has the form of a standard call but begins with Q (`Q1ABC`) is not standard for
the packer either. In type 4 it counts as a nonstandard call; in a c28 field it is rejected.

#### 1.3.2 The number space of c28

**Protocol**, except where marked.

| n28 | Meaning | Unpacked text |
|---|---|---|
| 0 | `DE` | `DE` |
| 1 | `QRZ` | `QRZ` |
| 2 | `CQ` | `CQ` |
| 3 – 1002 | CQ with three digits nnn: n28 = 3 + nnn | `CQ_nnn`, always three digits; types 1 and 2 show `CQ nnn` (1.5.1) |
| 1003 – 532443 | CQ with 1 to 4 letters | `CQ_ABCD`; types 1 and 2 show `CQ ABCD` |
| 532444 – 2063591 | not assigned | `<...>` (WSJT-X's choice: the unpacker treats it as an unknown hash) |
| 2063592 – 6257895 | hashed call: n28 = 2063592 + h22 (1.6) | `<CALL>` or `<...>` (1.6.5) |
| 6257896 – 268435455 | standard call | the call |

**CQ with letters.** Put the 1 to 4 letters right-aligned in 4 positions, with blanks on the
left. Take the A27 values v1..v4. Then m = ((v1·27 + v2)·27 + v3)·27 + v4 and n28 = 1003 + m.
Example `CQ DX`: `"  DX"` gives m = 4·27 + 24 = 132, n28 = 1135 (vector `CQ DX K1ABC FN42`).

To unpack, m = n28 − 1003 gives four A27 characters v1..v4 (v4 = m mod 27, and so on). Blanks at
the start and at the end are removed. If a blank stands between two letters, the field is
rejected. So `"  AB"` (the packer's form) and `"AB  "` both give `CQ AB`; the packer only makes the
first. m = 0 (n28 = 1003) gives no letters; types 1 and 2 then show `CQ`.

**Standard call.** To pack:

1. Find the position p of the call-area digit (2 or 3).
2. If p = 2, put one blank before the call. Fill with blanks on the right to 6 characters c1..c6.
3. Take i1 = A37(c1), i2 = A36(c2), i3 = A10(c3), i4 = A27(c4), i5 = A27(c5), i6 = A27(c6).
4. n = ((((i1·36 + i2)·10 + i3)·27 + i4)·27 + i5)·27 + i6.
5. n28 = n + 6257896.

To unpack: n = n28 − 6257896. Then i6 = n mod 27 and n = n div 27; in the same way i5 and i4
(with 27), i3 (with 10), i2 (with 36). The last quotient is i1 (0 to 36). The text is
A37[i1] A36[i2] A10[i3] A27[i4] A27[i5] A27[i6] with blanks removed at both ends. If it is not a
standard call (1.3.1, five rules), the field is rejected.

Example (vector `CQ K1ABC FN42`, bits 30–57): `K1ABC` has p = 2, so c1..c6 = `" K1ABC"`,
(i1..i6) = (0, 20, 1, 1, 2, 3), n = 3957069, n28 = 10214965 =
`0000100110111101111000110101`. In the same way `W9XYZ` gives 12751800.

**How the packer codes a token in a c28 field.** Which tokens a field accepts depends on the
message type (1.5). The coding is:

1. The words `DE`, `QRZ`, `CQ` and the CQ forms give their numbers.
2. A call in angle brackets, `<CALL>`, gives 2063592 + h22 of CALL (1.6.4).
3. A standard call (packer's rules) gives its number.
4. A compound call (with `/`) gives 2063592 + h22 of the call text itself, but only in the types
   0.1, 0.3, 0.4 and 3. The unpacker then shows it in angle brackets.

### 1.4 Other field codings

#### 1.4.1 g15: grid, acknowledgement or report (types 1 and 2)

Source: `packjt77_grammar.f90` (`pack77_parse_type12_source`, `pack77_report_index_from_snr`,
`pack77_snr_from_report_index`, `pack77_format_snr_report`, `to_grid4`), `packjt77.f90`
(`unpack77_decode_type12`).

**Protocol**, except where marked.

| g15 | Meaning | Unpacked text |
|---|---|---|
| 0 – 32399 | 4-character grid | grid, for example `FN42` |
| 32400 | — | rejected |
| 32401 | nothing | (no word) |
| 32402 | `RRR` | `RRR` |
| 32403 | `RR73` | `RR73` |
| 32404 | `73` | `73` |
| 32405 – 32767 | report: irpt = g15 − 32400 | report, see below |

**Grid.** A grid is 4 characters: letter A–R, letter A–R, digit, digit.
g15 = (L1 − A)·1800 + (L2 − A)·100 + D3·10 + D4. Example `FN42`: 5·1800 + 13·100 + 4·10 + 2 =
10342. To unpack: L1 = g15 div 1800; with r = g15 mod 1800, L2 = r div 100, D3 = (r mod 100) div
10, D4 = r mod 10.

**Report.** A report is a signal-to-noise value isnr from −50 to +50 dB.

- Packing: irpt = isnr + 35 for −30 ≤ isnr ≤ +50 (irpt 5..85), and irpt = isnr + 136 for
  −50 ≤ isnr ≤ −31 (irpt 86..105). g15 = 32400 + irpt.
- Unpacking: isnr = irpt − 35; if isnr > 50, isnr = isnr − 101.
- Text: a sign and two digits. Zero and positive values get `+` (`+00`, `+05`, `+50`); negative
  values get `-` (`-09`). A value of 100 or more has three digits and no sign.

Examples (vectors): `R-09` gives irpt 26, g15 = 32426, ir = 1; `-50` gives irpt 86, g15 = 32486.

The packer makes only irpt 5..105. For irpt 106..367 WSJT-X's unpacker uses the same formula and
shows `-30` for 106, `+50` for 186, `+51` to `+99` and then `100` to `231` (**WSJT-X's choice**).
`doc/user_guide/en/protocols.adoc` says reports go from −50 to +49; the code packs +50 too
(vector `K1ABC W9XYZ +50`).

The bit ir means "R". With a grid the text is `R FN42` (separate word); with a report it is
`R-09` (one word). With g15 32401..32404 the unpacker ignores ir; the packer sets ir = 0.

#### 1.4.2 f71: free text (type 0.0)

Source: `packjt77.f90` (`packtext77`, `unpacktext77`).

**Protocol.** A free text has at most 13 characters of A42.

1. Put the text right-aligned in 13 positions, with blanks on the left.
2. Take the A42 values v1..v13. The number is v = v1·42¹² + v2·42¹¹ + … + v13.
3. f71 is v as a 71-bit number (bits 1–71).

To unpack, take v from the 71 bits. Then v13 = v mod 42 and v = v div 42; repeat for v12 down to
v1. After these 13 steps the quotient left in v is ignored (71 bits hold more than 42¹³ values),
so a value of 42¹³ or more gives the same text as v mod 42¹³. The text is the 13 characters with
blanks removed at both ends. If the result is empty, the message is rejected.

Example (vector `TNX BOB 73 GL`): the values are 30 24 34 0 12 25 12 0 8 4 0 17 22,
v = 921681773063179598464,
f71 = `01100011111011011100111011100010101001001010111000000111111101010000000`.

#### 1.4.3 c58: a nonstandard call (type 4)

Source: `packjt77_grammar.f90` (`pack77_type4_n58_from_call_text`,
`pack77_type4_call_text_from_n58`).

**Protocol.** The call has 1 to 11 characters of A38. Put it right-aligned in 11 positions with
blanks on the left; c58 is the base-38 number of the A38 values, first character most
significant. To unpack, take 11 base-38 digits (the last character is c58 mod 38, then c58 div
38, and so on) and remove blanks at both ends. The quotient left after 11 steps is ignored, so a
c58 of 38¹¹ or more is not rejected; it gives the same text as c58 mod 38¹¹.

Example: `PJ4/K1ABC` → `"  PJ4/K1ABC"` → c58 = 115348937549825.

### 1.5 The message types

For each type: the text forms the packer accepts, the fields it writes, and the text the
unpacker gives. The words of a text are upper-cased and separated by single blanks (1.8.1). In
the forms, `<CALL>` is a call in angle brackets (1.6.4).

In the texts, the first call is the station called and the second call is the station that
sends: `K1ABC W9XYZ -11` is W9XYZ sending a report to K1ABC.

A **compound call** in this section is a text of 3 to 11 characters of A–Z, 0–9 and `/` with
exactly one `/`, which is neither the first nor the last character (for example `PJ4/K1ABC`,
`K1ABC/R`). The packer's parser accepts up to 13 characters, but the length check of the type
rejects a hashed call of more than 11 characters; so 11 is the limit.

#### 1.5.1 Types 1 and 2: standard message

Source: `packjt77_grammar.f90` (`pack77_parse_type12_source`, `pack77_parse_type12_call`),
`packjt77.f90` (`pack77_1_candidate`, `unpack77_decode_type12`).

**Text forms.** `FIRST SECOND [TAIL]`, 2 to 5 words.

FIRST is one of:

- `CQ`, `DE`, `QRZ`;
- `CQ` followed by a word of exactly 3 digits or of 1 to 4 letters (two words, for example
  `CQ DX`, `CQ TEST`, `CQ 123`); this is the CQ form of 1.3.2;
- `<CALL>`;
- a standard call (packer's rules), optionally followed by `/R` or `/P` (for example `K1ABC/R`).

SECOND is `<CALL>` or a standard call with optional `/R` or `/P`. `CQ`, `DE` and `QRZ` are not
allowed as SECOND.

TAIL is one of:

| TAIL | ir | g15 |
|---|---|---|
| none | 0 | 32401 |
| grid, for example `FN42` | 0 | grid |
| `R` grid (two words) | 1 | grid |
| `RRR`, `RR73`, `73` | 0 | 32402, 32403, 32404 |
| report `+NN` or `-NN` (sign and exactly two digits, −50..+50) | 0 | 32400 + irpt |
| `R+NN` or `R-NN` (one word) | 1 | 32400 + irpt |

Rules:

1. With a CQ form as FIRST, TAIL must be none or a grid. (`CQ K1ABC RR73` is the grid RR73;
   `CQ K1ABC 73` is not a type 1 message.)
2. After a FIRST that is not a CQ form, `RR73` is the acknowledgement, not the grid.
3. If FIRST is a CQ form, SECOND must not be in angle brackets.
4. If one call is in angle brackets, the other must not have `/R` or `/P`. If both are in angle
   brackets, neither may contain `/`.
5. `/R` and `/P` may not be mixed in one message.
6. i3 = 2 if a call has `/P`, else i3 = 1. ipa = 1 if FIRST has `/R` or `/P`, ipb the same for
   SECOND. The c28 field holds the call without the suffix.
7. A compound call without angle brackets is not allowed here.

**Unpacked text.** `FIRST SECOND [TAIL]`:

1. Each c28 field is unpacked (1.3.2). `CQ_` becomes `CQ ` (`CQ DX`, `CQ 123`).
2. If ipa = 1, `/R` (type 1) or `/P` (type 2) is appended to FIRST, but only if FIRST is not in
   angle brackets and is one word of at least 3 characters. So `CQ`, `DE`, `CQ DX` and `CQ 123`
   never get a suffix (ipa is ignored), but `QRZ` does. The same for SECOND with ipb.
3. TAIL from g15 and ir (1.4.1).
4. Receive only (**WSJT-X's choice**): if the station's own call is set and the c28 of FIRST is
   2063592 + h22 of the own call, FIRST is shown as `<OWN>`.

The message is rejected if a c28 field is rejected (1.3.2), if g15 = 32400, or if the c28 of
FIRST is a CQ value (2 to 532443) and either g15 ≤ 32399 with ir = 1, or g15 ≥ 32402. (So `CQ`
with a grid, with a grid `RR73`, or with nothing is accepted.)

Examples (vectors, fields separated by blanks: c28 ipa c28 ipb ir g15 i3):

```
CQ K1ABC FN42          0000000000000000000000000010 0 0000100110111101111000110101 0 0 010100001100110 001
K1ABC W9XYZ R-09       0000100110111101111000110101 0 0000110000101001001110111000 0 1 111111010101010 001
K1ABC/R W9XYZ EN37     0000100110111101111000110101 1 0000110000101001001110111000 0 0 010000101011001 001
W9XYZ <PJ4/K1ABC> -11  0000110000101001001110111000 0 0000001101010010101100001010 0 0 111111010101000 001
```

In the last one the second c28 is 2063592 + 1420834, where 1420834 is h22 of `PJ4/K1ABC` (1.6.1),
and -11 gives irpt 24, g15 = 32424.

#### 1.5.2 Type 4: one nonstandard call

Source: `packjt77_grammar.f90` (`pack77_parse_type4_source`, `pack77_valid_type4_c11`),
`packjt77.f90` (`pack77_4_candidate`, `unpack77_decode_type4`).

**Text forms** (2 or 3 words):

| Form | iflip | icq | nrpt |
|---|---|---|---|
| `<CALL> NONSTD [END]` | 0 | 0 | END |
| `NONSTD <CALL> [END]` | 1 | 0 | END |
| `CQ NONSTD` | 0 | 1 | 0 |

- NONSTD is 1 to 11 characters of A38 and is not a standard call by the packer's rules (1.3.1).
  After `CQ` it must have at least 5 characters. The parser does not check NONSTD further: any
  word of A38 characters is accepted. So `<K1ABC> 73` and `<K1ABC> RRR` are type 4 with NONSTD =
  `73` and `RRR` (type 1 rejects them because `73` and `RRR` are not calls).
- END is none (nrpt 0), `RRR` (1), `RR73` (2) or `73` (3), as the third word.
- Exactly one of the two calls is in angle brackets; `CQ <CALL>` is not allowed.

**Fields.** h12 is the 12-bit hash (1.6.1) of the call in angle brackets, or, for `CQ NONSTD`, of
NONSTD itself. c58 is NONSTD (1.4.3). iflip, nrpt, icq as in the table.

**Unpacked text.** NONSTD from c58; HASH is the h12 shown as in 1.6.5.

- icq = 0, iflip = 0: `HASH NONSTD [END]`.
- icq = 0, iflip = 1: `NONSTD HASH [END]`.
- icq = 1: `CQ` and the second call; nrpt is ignored. With iflip = 0 this is `CQ NONSTD`. With
  iflip = 1 it is `CQ <...>` or `CQ <CALL>`, and the message is rejected (1.7).

Own-call rules (**WSJT-X's choice**): on receive with iflip = 0, HASH is shown as `<OWN>` if h12
equals h12 of the own call and either NONSTD equals the DX call set by the operator or the table
gives `<...>`. On transmit with iflip = 1, HASH is shown as `<OWN>` if h12 equals h12 of the own
call.

Examples (vectors, fields: h12 c58 iflip nrpt icq i3):

```
<W9XYZ> PJ4/K1ABC RRR  111100110001 0000000000011010001110100011000100011100101010100000000001 0 01 0 100
CQ YW18FIFA            001011110001 0000000000000000111011101110001110011111101010110000100111 0 00 1 100
```

h12 of `W9XYZ` is 3889; h12 of `YW18FIFA` is 753.

#### 1.5.3 Type 0.0: free text

Source: as 1.4.2 and 1.8.4.

The text is at most 13 characters of A42 after upper-casing and joining blanks (1.8.1). f71 as
in 1.4.2. The unpacked text is the 13 characters without blanks at both ends. A text that fits no
other form becomes free text by the rules of 1.8.4.

#### 1.5.4 Type 0.1: DXpedition

Source: `packjt77_grammar.f90` (`pack77_parse_dxpedition_source`, `pack77_parse_dxpedition_report`),
`packjt77.f90` (`pack77_01_candidate`, `pack77_dxpedition_render_fits`, `unpack77_decode_i3_0`).

**Text form** (exactly 5 words): `CALL1 RR73; CALL2 <CALL3> REPORT`.

- CALL1 and CALL2 are each a standard call (packer's rules) or a compound call (1.5); a
  compound call is hashed (1.3.2). Angle brackets are not allowed for CALL1 and CALL2.
- `<CALL3>` is required; its 10-bit hash goes into h10.
- REPORT is `+NN` or `-NN`, from −30 to +32, and even. r5 = (isnr + 30) div 2 (0..31).
- The unpacked text, with a hashed call counted as its length + 2, must have at most 37
  characters.

**Unpacked text**: `CALL1 RR73; CALL2 HASH REPORT` with report 2·r5 − 30, written as in
1.4.1 (r5 = 15 gives `+00`). HASH from h10 (1.6.5). Rejected if a c28 field is rejected or is 0,
1 or 2 (DE, QRZ, CQ). WSJT-X's choice: on receive, HASH is shown as `<DX>` if h10 equals h10 of
the DX call set by the operator; on transmit, as `<OWN>` if h10 equals h10 of the own call.

Example (vector `K1ABC RR73; W9XYZ <KH1/KH7Z> -08`, fields c28 c28 h10 r5 n3 i3):

```
0000100110111101111000110101 0000110000101001001110111000 0011001001 01011 001 000
```

h10 of `KH1/KH7Z` is 201; −08 gives r5 = 11. The parser rejects an odd report such as −11; such
a text cannot be encoded (it is too long for free text, and `<` is not in A42). `77bit.txt` does
not state the even rule.

#### 1.5.5 Types 0.3 and 0.4: ARRL Field Day

Source: `packjt77_grammar.f90` (`pack77_parse_field_day_source`, `pack77_parse_field_day_exchange`),
`packjt77.f90` (`pack77_03_candidate`, `pack77_field_day_render_fits`, `unpack77_decode_i3_0`).

**Text form** (4 or 5 words): `CALL1 CALL2 [R] EXCH SECTION`.

- CALL1, CALL2: as in 0.1 (standard, or compound and hashed; no angle brackets).
- EXCH: the number of transmitters ntx (1 to 32, no leading zero) followed by the class letter A
  to F. `06A`, `0A`, `33A`, `6G` are rejected.
- SECTION: an entry of the ARRL/RAC table (1.2), exactly.
- Length: as in 0.1, the unpacked text must fit in 37 characters.

**Fields.** ntx 1..16: type 0.3, intx = ntx − 1. ntx 17..32: type 0.4, intx = ntx − 17.
nclass = class − `A` (0..5). isec = table position (1..86). ir = 1 with `R`.

**Unpacked text**: `CALL1 CALL2 [R ]<ntx><class> <SECTION>`, ntx = intx + 1 (+ 16 for 0.4),
class = `A` + nclass. Rejected if isec is 0 or above 86, or if a c28 field is rejected or is 0, 1
or 2. nclass 6 and 7 are not rejected; they show `G` and `H` (**WSJT-X's choice**).

Examples (vectors, fields c28 c28 ir intx nclass isec n3 i3):

```
W9XYZ K1ABC 16D NB     0000110000101001001110111000 0000100110111101111000110101 0 1111 011 1010110 011 000
PJ4/K1ABC W9XYZ 6A WI  0000001101010010101100001010 0000110000101001001110111000 0 0101 000 1001100 011 000
```

The second is unpacked as `<PJ4/K1ABC> W9XYZ 6A WI`: the compound call is hashed (h22 1420834).
`K1ABC W9XYZ R 17B EMA` is 0.4 with intx 0, nclass 1, isec 11.

#### 1.5.6 Type 3: ARRL RTTY Roundup

Source: `packjt77_grammar.f90` (`pack77_parse_type3_source`, `pack77_type3_display_fits`),
`packjt77.f90` (`pack77_3_candidate`, `unpack77_decode_type3`).

**Text form** (4 to 6 words): `[TU;] CALL1 CALL2 [R] RST EXCH`.

- `TU;` as first word gives itu = 1.
- CALL1, CALL2: as in 0.1 (standard, or compound and hashed; no angle brackets).
- RST is `5N9` with N from 2 to 9; r3 = N − 2.
- EXCH is a serial number of exactly 4 digits from `0001` to `7999` (s13 = the number), or an
  entry of the RTTY multiplier table, exactly (s13 = 8000 + position, 8001..8171).
- The unpacked text (hashed call counted as length + 2) must fit in 37 characters.

**Unpacked text**: `[TU; ]CALL1 CALL2 [R ]5N9 EXCH`, EXCH as 4 digits with leading zeros or as
the table entry. Rejected if s13 is 0, 8000 or above 8171, if a c28 field is rejected, or if the
text is longer than 37 characters.

Example (vector `TU; W9XYZ G8ABC R 559 0013`, fields itu c28 c28 ir r3 s13 i3):

```
1 0000110000101001001110111000 0000100100011111010011110010 1 011 0000000001101 011
```

`K1ABC HB9BLA R 539 ON` has s13 = 8054. `77bit.txt` calls this type obsolete; WSJT-X still packs
it.

#### 1.5.7 Type 5: EU VHF contest with hashed calls

Source: `packjt77_grammar.f90` (`pack77_parse_type5_source`), `packjt77.f90`
(`pack77_5_candidate`, `unpack77_decode_type5`).

**Text form** (4 or 5 words): `<CALL1> <CALL2> [R] EXCH GRID6`.

- Both calls in angle brackets. h12 is the 12-bit hash of CALL1, h22 the 22-bit hash of CALL2.
- EXCH is exactly 6 digits: two report digits 52 to 59 and a serial number 0001 to 2047. r3 =
  report − 52, s11 = serial.
- GRID6 is exactly 6 characters: a grid (1.4.1) and two letters A–X.
  g25 = g15(first 4 characters)·576 + (L5 − A)·24 + (L6 − A).

**Unpacked text**: `HASH12 HASH22 [R ]NNSSSS GRID6` with NN = 52 + r3 and SSSS the serial with
4 digits. Rejected if s11 = 0 or g25 > 18662399. WSJT-X's choice: HASH12 is shown as `<OWN>` if
h12 equals h12 of the own call.

The packer saves both calls in the hash tables when it packs this type (1.6.3); the unpacker
saves no call from it.

Example (vector `<PA9XYZ> <G4ABC/P> 570123 IO91NP`, fields h12 h22 ir r3 s11 g25 i3):

```
100001111011 1100100010111110010011 0 101 00001111011 0100010111010110000000111 101
```

h12 of `PA9XYZ` is 2171, h22 of `G4ABC/P` is 3288979, r3 = 5, s11 = 123,
g25 = 15891·576 + 13·24 + 15 = 9153543.

#### 1.5.8 Type 0.5: telemetry

Source: `packjt77.f90` (`pack77_05`, `unpack77_decode_i3_0`).

**Text form**: one word of 1 to 18 hexadecimal digits (`0-9`, `A-F`, also lower case). The digits
are right-aligned in 18 positions with zeros on the left and cut into three groups of 6 hex
digits: t23, t24, t24. The first group must be below 800000 hex (23 bits), so an 18-digit text
must begin with 0 to 7.

**Unpacked text**: the three fields as 18 upper-case hex digits with leading zeros. So the text
`A` is unpacked as `00000000000000000A` (vector). The unpacker never rejects this type.

Example (vector `123456789ABCDEF012`): t23 = 123456 hex, t24 = 789ABC hex, t24 = DEF012 hex.

#### 1.5.9 Type 0.6: WSPR-style messages

Source: `packjt77_grammar.f90` (`pack77_parse_wspr_source`, `pack77_parse_wspr_dbm`,
`pack77_wspr_affix_index`, `pack77_wspr_affix_text`, `to_grid`), `packjt77_schema.f90` (WSPR
schemas, `pack77_wspr_payload_type`), `packjt77.f90` (`pack77_06_candidate`).

Three layouts; bits 51–71 are zero in all of them.

| Subtype | Selected by | Fields |
|---|---|---|
| 1 | bit 50 = 0, bit 49 = 0 | c28 (1–28), g15 (29–43), dbm 5 (44–48), 0 (49), 0 (50), zero (51–71), n3, i3 |
| 2 | bit 50 = 1 | c28 (1–28), affix 16 (29–44), dbm 5 (45–49), 1 (50), zero (51–71), n3, i3 |
| 3 | bit 50 = 0, bit 49 = 1, bits 48–50 = 010 | h22 (1–22), g25w (23–47), 010 (48–50), zero (51–71), n3, i3 |

**Power.** A power P of 0 to 60 dBm, written without leading zero. dbm = round(0.3 · P) (rounded
half away from zero), and the packer accepts P only if round(dbm · 10 / 3) = P. The accepted
powers are 0, 3, 7, 10, 13, 17, 20, 23, 27, 30, 33, 37, 40, 43, 47, 50, 53, 57, 60 (dbm 0..18).
The unpacker shows round(dbm · 10 / 3).

**Subtype 1**, text `CALL GRID4 P` (3 words): a standard call (packer's rules), a 4-character
grid and a power. Example `K1ABC FN42 37`: c28 10214965, g15 10342, dbm 11. Unpacked:
`CALL GRID4 P`.

**Subtype 2**, text `PFX/CALL P` or `CALL/SFX P` (2 words, the first 5 to 10 characters, the power
1 or 2 digits), with CALL a standard call. The affix field:

- If the `/` is at position 2, 3 or 4, the part before it is a prefix of 1 to 3 characters of A36,
  affix = its base-36 value (0..46655).
- Else the part after it is a suffix: 1 character (A36 value d), 2 characters (36·d1 + d2), or 3
  characters with a digit last (360·d1 + 10·d2 + d3); affix = 46656 + that value.
- The affix must unpack to the same text. This rejects a prefix or suffix that begins with `0`
  and has more than one character.

To unpack: an affix below 46656 is a prefix: its base-36 digits, written without leading zeros;
affix 0 is the prefix `0` (so `0/K1ABC 37` packs and unpacks). Else n = affix − 46656: n ≤ 35 is 1
character, n ≤ 1295 is 2 characters (n div 36, n mod 36), n ≤ 12959 is 3 characters (n div 360,
(n div 10) mod 36, n mod 10); a larger n is rejected. Unpacked text `PFX/CALL P` or `CALL/SFX P`.
Example `PJ4/K1ABC 37`: c28 of `K1ABC` 10214965, affix = (25·36 + 19)·36 + 4 = 33088, dbm 11.

**Subtype 3**, text `<CALL> GRID` (hash and a 4- or 6-character grid). The FT8 and FT4 packer
never makes it: WSJT-X packs it only when the caller asks for WSPR's 50-bit form (FST4W). The
unpacker does unpack it: h22 as in 1.6.5, and g25w = g15·625 + s5·25 + s6. To unpack, s6 = g25w
mod 25, s5 = (g25w div 25) mod 25, g15 = g25w div 625. s5 and s6 are the subsquare letters, A = 0
to X = 23. If both are 24, the grid has only 4 characters. If only one of them is 24, the
unpacker writes the letter `Y` for it. Rejected if bits 48–50 are not 010 or if g15 ≥ 32400.

Also rejected: bits 51–71 not zero; dbm above 18; in subtype 1 a rejected c28 field or g15 ≥
32400; in subtype 2 a rejected c28 field or an affix above 46656 + 12959.

#### 1.5.10 Reserved types

Types 0.2, 0.7, 6 and 7 have no text form. The unpacker rejects them (1.7).

### 1.6 Hashed calls

#### 1.6.1 The hash function

Source: `packjt77.f90` (`ihashcall`, `ihashcall_from_n8`).

**Protocol.**

1. Take the call text, upper case, without angle brackets. Use its first 11 characters; fill with
   blanks on the right to 11 characters.
2. n8 = the base-38 number of the A38 values, first character most significant
   (n8 = (…(v1·38 + v2)·38 + …)·38 + v11).
3. x = (47055833459 · n8) mod 2⁶⁴.
4. The m-bit hash is the top m bits of x: h = x div 2^(64 − m), for m = 10, 12 or 22.

So h12 = h22 div 2¹⁰ and h10 = h22 div 2¹² for the same call.

Example `PJ4/K1ABC`: n8 = 166563865821947300, x = 0x56B88ABBB47A2CAC, h22 = 1420834, h12 = 1387,
h10 = 346. The vectors confirm h22 = 1420834 (in `W9XYZ <PJ4/K1ABC> -11`), h12 of `W9XYZ` = 3889
and h10 of `KH1/KH7Z` = 201.

The call text is hashed exactly as written: `K1ABC/R`, `K1ABC/P` and `K1ABC` have different
hashes. WSJT-X does not check that a call in angle brackets uses only A38 characters; for another
character the code uses the value −1, and the result is not described here.

#### 1.6.2 Where hashes are carried

| Hash | Type and field |
|---|---|
| h22 | c28 fields of types 1, 2 (call in angle brackets), 0.1, 0.3, 0.4, 3 (compound call hashed by the packer); h22 field of type 5 (second call); h22 field of type 0.6 subtype 3 |
| h12 | type 4 (the call in angle brackets, or NONSTD after CQ); type 5 (first call) |
| h10 | type 0.1 (the third call) |

#### 1.6.3 The hash tables

Source: `packjt77.f90` (`save_hash_call_core`, `hash10_core`, `hash12_core`, `hash22_core`,
`commit_hash_facts`, `apply_unpack77_effects`, `unpack77_for_state`).

**WSJT-X's choice.** A hash cannot be turned back into a call. WSJT-X keeps tables of calls it has
seen:

- `calls10`: 1024 places, indexed by h10.
- `calls12`: 4096 places, indexed by h12.
- `calls22`: a list of at most 1000 pairs (h22, call), newest first.

To **save** a call:

1. Do nothing if the text is empty or begins with `<...>`. (This test is made before the angle
   brackets are removed.)
2. Remove a leading `<` and everything from `>` on. Do nothing if fewer than 3 characters remain.
3. Put the call into `calls10` at its h10 and into `calls12` at its h12, replacing what was
   there, unless it equals the station's own call.
4. If `calls22` holds its h22, replace the call of that entry. Else insert (h22, call) at the top
   and drop the oldest entry beyond 1000.

The tables are kept for the whole session. By default one state serves FT8 transmit, FT8 receive
and FT4 transmit; the FT4 decoder gets its state from its caller.

Who saves which call:

- **The packer**, when it chooses a message of type 0.1, 0.3, 0.4, 0.6, 1, 2, 3, 4 or 5, saves
  every call it put into a c28 field (standard or hashed) and every call it hashed into h10, h12 or
  h22. It does not save NONSTD of a type 4 message that is not CQ. Free text and telemetry save
  nothing.
- **The unpacker**, only when it does not reject the message, saves: in types 1 and 2 the second
  call (with `/R` or `/P` if present), if it is not in angle brackets; in type 4 with iflip = 0 the
  NONSTD call; in type 0.6 subtype 1 the call, in subtype 2 the call with its affix (for example
  `PJ4/K1ABC`). It saves nothing from the other types. This holds on transmit too: `genft8` and
  `genft4` unpack what they packed. In a decoder run it saves from each message it accepts, also
  one the FT8 decoder rejects after the unpacking (`lib/ft8/ft8b.f90`: the contest-only texts and
  the weak and badly synchronized of 3.1.3) and one whose text was given before in the period. What
  a decoder rejects before the unpacking saves nothing. In FT4 (`lib/ft4_decode.f90`) no test
  follows the unpacking.
- **The own call**, when it has at least 3 characters, is saved by the unpacker
  (`unpack77_for_state`), at its first unpacking after the call changed, before it unpacks; by
  rule 3 it goes only into `calls22`. In a decoder run the unpacker compares the call that
  `lib/ft8/ft8b.f90` and `lib/ft4_decode.f90` set. The SuperFox decoder (`lib/superfox`) sets
  none, so its unpacking saves no own call of its decoder run. `genft8` (`lib/ft8/genft8.f90`) and
  `genft4` set none either: a text packed to transmit saves the own call only where the packer or
  the unpacker saves it as a call of that text. In a decoder run in which no decode happens because
  of its audio (3.2.1), and in the FT8 decoder runs of stages 41 and 47 at depth 1
  (`lib/ft8_decode.f90`, 3.5.1), nothing is unpacked, so it is not saved either.
- **The decoder** packs and unpacks texts of its own, and packer and unpacker save as above:
  - When it prepares its a-priori decoding, also while AP is off, and only with a MyCall of at
    least 3 characters:
    - FT8 (`lib/ft8/ft8apset.f90`, called by `lib/ft8_decode.f90`), in each decoder run but those
      of stages 41 and 47 at depth 1: it saves DxCall, then takes "MyCall DxCall RRR". When DxCall
      has fewer than 3 characters the text is "MyCall KA1ABC RRR", and `KA1ABC` is saved. A MyCall
      that is not a standard call stands in angle brackets.
    - FT4 (`lib/ft4_decode.f90`), in its first decoder run and in each one whose MyCall or DxCall
      differs from the one before: it takes "MyCall DxCall RR73", or "MyCall MyCall RR73" without
      a DxCall. Where the packer takes none of the types 1 to 5 for that text, as with a
      nonstandard callsign (1.5.1, 1.5.2), none of the calls of the text is saved. A changed own
      call is saved all the same: the unpacker is called after the packer without a condition.
  - In a7 (`ft8_a7d` in `lib/ft8/ft8_a7.f90`), only when a7 runs (3.5.10): for each entry it
    tries, each of its 206 messages in order, whether or not it then accepts one. Of a `CQ` entry
    only message 5 can save: the packer refuses a call beginning with Q in types 1 and 2
    (`pack77_type12_standard_call`, 1.3.1), so the texts with `QU1RK` pack as free text or not at
    all, and the forms with `<CQ>` or `CQ <call_2>` are none of the packer's (1.5.1, 1.5.2, 1.6.4).
  - In a8 (`ft8_a8d` in `lib/ft8/ft8_a8d.f90`), only when a8 runs (3.5.11): each message of its
    list in order, whether or not it then accepts one. A blank message saves nothing.
  - a7 and a8 pack with the truncating fallback (1.8.4) and unpack what gave a type
    (`genft8_for_state`).
  - In a decoder run in which no decode happens because of its audio (3.2.1: an RMS below 0.5, or
    in FT4 no non-zero sample) it packs and unpacks nothing, so its a-priori preparation, a7 and
    a8 save nothing. Such a decoder run counts in FT4 neither as the first one nor as the one
    before.

WSJT-X also keeps a list of the ten most recently decoded calls; FT8 and FT4 messages do not
depend on it.

#### 1.6.4 Calls in angle brackets in the packer

Source: `packjt77_grammar.f90` (`pack77_valid_hash_call_token`), `packjt77.f90`
(`pack77_hash_index`, `pack28_core`).

A token `<CALL>` is valid if it has 5 to 13 characters including the brackets, begins with `<`,
ends with `>` and has no other `<` or `>`. So CALL has 3 to 11 characters. The packer hashes CALL
(1.6.1) for the field: h22 in a c28 field, h12 or h10 where the type has those fields. The text
inside is not checked further: it need not be a valid call.

Angle brackets are allowed where the forms of 1.5 show them: in types 1 and 2 (either call), type 4
(exactly one call), type 0.1 (third call only, required), type 5 (both calls, required). They are
not allowed in the call fields of 0.1, 0.3, 0.4 and 3; there the packer hashes a compound call
itself, and the unpacker shows it in angle brackets (vector `PJ4/K1ABC W9XYZ 6A WI` →
`<PJ4/K1ABC> W9XYZ 6A WI`).

#### 1.6.5 How the unpacker shows a hash

**WSJT-X's choice**; the bits do not change. A hash field is looked up in its table (h22 in
`calls22`, newest first; h12 in `calls12`; h10 in `calls10`). If a call is found, the text is
`<CALL>`; else it is `<...>`. This text is cut to 13 characters, so for a call of more than 11
characters the closing `>` is lost. The own-call and DX-call rules of 1.5.1, 1.5.2, 1.5.4 and 1.5.7
come after the lookup.

### 1.7 What the unpacker rejects

Source: `packjt77.f90` (`unpack77_core` and the routines it calls); `packjt77_schema.f90` rejects a
field outside its range.

The unpacker returns a text and a flag. When the flag says "rejected", the bits give no message.
`genft8` and `genft4` then report `*** bad message ***`; a decoder drops the candidate (part 3),
except in a7 and a8, where the message stays in the list tried (3.5.10, 3.5.11).

| Type | Rejected when |
|---|---|
| any | i3 = 6 or 7; the text begins with `CQ <` |
| 0.x | n3 = 2 or 7 |
| 0.0 | the 13 characters are all blank (for example f71 = 0) |
| 0.1 | a c28 field is rejected, or is 0, 1 or 2 |
| 0.3, 0.4 | isec = 0 or isec > 86; a c28 field is rejected, or is 0, 1 or 2 |
| 0.5 | never |
| 0.6 | see 1.5.9 |
| 1, 2 | a c28 field is rejected; g15 = 32400; first c28 in 2..532443 and (g15 ≤ 32399 with ir = 1, or g15 ≥ 32402) |
| 3 | s13 = 0, 8000 or > 8171; a c28 field is rejected; the text is longer than 37 characters |
| 4 | only by the `CQ <` rule (icq = 1 with iflip = 1) |
| 5 | s11 = 0; g25 > 18662399 |

A c28 field is rejected when it is in the standard-call range and its text is not a standard call
(1.3.1), or when it is a CQ letter form with a blank between letters (1.3.2). A hash that is not
in the table is not rejected; it is shown as `<...>`.

The unpacked text has at most 37 characters. Only type 3 is rejected when its text is longer; in
the other types a longer text (possible in 0.1 and 5 when long hashed calls are found in the
tables) is cut after 37 characters.

Values that are not rejected although the packer never makes them: c28 532444..2063591 (shown as
`<...>`), CQ letters stored left-aligned (1.3.2), g15 reports with irpt 106..367 (1.4.1), the ir
bit with g15 32401..32404, nrpt with icq = 1, nclass 6 and 7, f71 values of 42¹³ and more, c58
values of 38¹¹ and more. The FT8 decoder also drops some types before unpacking and, outside
contest mode, some unpacked texts; that is part 3.

`packjt77.f90` also holds a stricter unpacker variant (`unpack77_configured`). Only the
alternative decoder in `lib/ft8var` uses it.

### 1.8 The packer: how WSJT-X chooses the type of a text

Source: `packjt77.f90` (`pack77_encode_core`, `pack77_encode_result`, `take_candidate`,
`pack77_free_text_exact`, `pack77_legacy_truncating_result`, `pack77_normalized_message`),
`packjt77_grammar.f90` (`pack77_split_source_tokens`, `pack77_gate_message_checks`).

The forms of 1.5 overlap. For example `73` is telemetry and also free text, and `K1ABC FN42 37` is
WSPR subtype 1 and also free text. The order below decides the bits, so it is needed to get
WSJT-X's bits. The order is **WSJT-X's choice**; a receiver unpacks any of the forms.

#### 1.8.1 Upper case, blanks and words

1. Only the first 37 characters of the input are used. This cut text is called the **raw text**
   below.
2. The NUL character counts as a blank. `a`–`z` become `A`–`Z`; no other character changes.
3. Leading and trailing blanks are removed, and each run of blanks becomes one blank. Only the
   blank separates words.
4. The text has a **word overflow** if it has more than 19 words or a word of more than 13
   characters.

The parsers of 1.5 and free text work on the result of steps 2 and 3.

#### 1.8.2 The order

Let SPECIAL be true if the raw text, before upper-casing and with no blank removed, begins with
`CQ `, `DE ` or `QRZ ` (blank-padded: a raw text that is exactly `DE` counts). Lower case `de`
does not count.

1. If the text has a word overflow:
   1. if SPECIAL is false, try 0.5 (1.5.8);
   2. then try exact free text (1.8.4);
   3. then go to step 6.
2. If SPECIAL is false: try 0.1, then 0.3/0.4, then, if the text has exactly one word, 0.5.
3. Try 0.6 (subtypes 1 and 2 only).
4. Try type 1/2, then type 3, then type 4, then type 5.
5. Try exact free text.
6. Try the truncating fallback (1.8.4).
7. If nothing fits, the text cannot be encoded; `genft8` and `genft4` report `*** bad message ***`.

The first form that fits gives the bits. In steps 2 to 4, except 0.5, a form fits only if it also
passes the round-trip check (1.8.3). If it fails, the packer goes on with the next form.

SPECIAL changes the result in one case only: the one-word text `DE` (raw, upper case, without
leading blank) is free text, not telemetry, while `de` is telemetry `0000000000000000DE`. In step
1 and for 0.1 and 0.3/0.4 SPECIAL changes nothing, because a text that begins with one of these
words never fits them.

Consequences of this order (vectors): `A` and `CAFE` are telemetry, not free text; `K1ABC FN42 37`
is 0.6, not free text; `CQ AB1 FN42` is free text because `AB1` fails the round-trip check of
type 1.

#### 1.8.3 The round-trip check

For each candidate of steps 2 to 4 (not 0.5) the packer unpacks its bits at once, as on
transmit with no own call and no DX call, using the hash tables as they are before this message
(the calls of this message are not saved yet). The candidate fits only if:

1. the unpacker does not reject it;
2. the unpacked text has as many words as the input (after 1.8.1);
3. each unpacked word equals the input word, or equals the input word in angle brackets, or is
   `<...>` while the input word (without its angle brackets) is a call this candidate hashed and
   has at most 11 characters;
4. the unpacked text, with each `<...>` counted as the length of its call + 2, has at most 37
   characters.

Effects: a call with no letter after the digit (`AB1`) is rejected in every type, and a hashed call
is rejected if the table already holds another call with the same hash (the unpacked word is then
that other call).

#### 1.8.4 Free text and the truncating fallback

**Exact free text**: the text of 1.8.1 has at most 13 characters, all of A42. It is packed as 0.0.

**Truncating fallback** (used by `genft8` and `genft4`): take the first 13 characters of the text
of 1.8.1. If the text is empty, or one of these 13 characters is not in A42, the text cannot be
encoded. Else pack these 13 characters as 0.0. The characters after the 13th are not checked.
Examples (vectors): `K1ABC W9XYZ 33A WI` → `K1ABC W9XYZ 3`, `TNX BOB 73 GL!` → `TNX BOB 73 GL`,
`K1ABC W9XYZ -51` → `K1ABC W9XYZ -`; `TU; K1ABC W9XYZ RR73` cannot be encoded (`;` is in the first
13 characters).

The packed text then differs from the input. WSJT-X shows the unpacked text as the message sent.

After the type is chosen, the packer saves the calls of the message (1.6.3).

### 1.9 FT8 and FT4

Source: `lib/ft8/genft8.f90`, `lib/ft4/genft4.f90`, `lib/ft4/ft4sim.f90`, `widgets/mainwindow.cpp`.

The message level is the same for FT8 and FT4. WSJT-X sends FT8 through `genft8` and FT4 through
`genft4`; both run the same packer with the truncating fallback and the same unpacker. So the same
input text gives the same 77 bits in both modes. In the vector files, the 114 texts that both
`ft8code` and `ft4sim` encode give equal bits.

Two differences lie outside the packer:

- **Input handling.** Before packing, `genft4` ends the input at its first NUL character and
  removes leading blanks. `genft8` passes the input on unchanged, and the packer then treats NUL
  as a blank (1.8.1). Only texts with NUL or leading blanks are affected (also the SPECIAL test of
  1.8.2).
- **Scrambling.** FT4 changes the 77 bits with the sequence `rvec` before the checksum; that is
  part 2.

The test tool `ft4sim` adds a check of its own: after `genft4` it packs the unpacked text again,
without the truncating fallback, and stops with `Cannot encode message` unless that succeeds. So
it refuses every text where the packer hashed a compound call written without angle brackets: the
unpacked text then has the call in angle brackets, and types 0.3, 0.4 and 3 do not accept angle
brackets. Four vectors are refused for this reason: `PJ4/K1ABC W9XYZ 6A WI`, `K1ABC/R W9XYZ 6A WI`,
`PJ4/K1ABC W9XYZ 579 MA`, `W9XYZ K1ABC/R 579 MA`. This check is only in `ft4sim`. `genft4` packs
these texts like `genft8`, and WSJT-X sends them in FT4.

### 1.10 Comparing with WSJT-X's vectors

Source: `lib/ft8/ft8code.f90`, `lib/ft4/ft4sim.f90`; the vector files
`fixtures/transmit/ft8code-vectors.json` and `fixtures/transmit/ft4/ft4sim-vectors.json`.

Each vector comes from one run of the tool (`ft8code "<message>"`, `ft4sim "<message>" ...`), so
each starts with empty hash tables and with no own call and no DX call. `ft8code` upper-cases the
text and joins blanks before packing. The unpacked text of a vector is the transmit unpacking
right after packing; at that time the packer has already saved the calls of the message (1.6.3).
That is why 28 FT8 and 24 FT4 vectors show a found call, `<CALL>`, and not `<...>`. A comparison
must therefore pack and unpack each vector with fresh, empty tables, in this order. A text that
cannot be encoded appears in the FT8 file with type `*.`, 77 zero bits, a zero checksum, zero
parity bits and 79 zero tones, and the unpacked text `*** bad message ***`; in the FT4 file it has
`"encoded": false` and the tool's output `Cannot encode message: <text>` (also for the four texts
of 1.9).

## 2. The signal: from the 77 bits to the audio

This part starts from the 77 bits of a message (section 1) and ends at the audio samples of
one transmission and its place in the period. The multi-signal Fox transmission of DXpedition
mode and SuperFox are out of scope.

Counting: bits, symbols, tones and table rows are counted from 1 (bit 1 is the first bit of
the 77, as WSJT-X writes them, and the most significant). Samples and the positions in the
arrays of section 2.7 are counted from 0 (sample 0 is the first sample).

Versions:

- The rules come from WSJT-X's source at commit `0f7d5928449ec747c3d1f6da1306f8c94404c3a9`.
- The pinned tables `generator.dat` and `parity.dat` (in `fixtures/decoder/protocol-data/`)
  come from the archive `ft4_ft8_protocols.tgz` that goes with the QEX paper (Franke,
  Somerville, Taylor, "The FT4 and FT8 Communication Protocols", QEX July/August 2020; here
  "QEX"), as `provenance.json` records. They are equal to the tables of the commit (checked
  by program, value by value).
- The worked values and WAV files (in `fixtures/transmit/`) were made with the Windows
  programs of WSJT-X 3.3.0-beta5 (revision d89fe3): `ft8code` and `ft8sim`, and `ft4sim`
  from its utilities package. The rules of the commit reproduce every value of these files,
  and the samples to the precision stated in section 2.10.
- One difference between the versions: at the commit, `genft4` returns the 77 bits before
  scrambling; the beta5 `ft4sim` prints them after scrambling (field `scrambled77`).
- For a text that cannot be encoded, `ft8code` prints 77 zero bits, a zero checksum, 83 zero
  parity bits and 79 zero tones (not even the Costas arrays). Such output is not a signal.

### 2.1 The steps and the figures of each mode

Source: `lib/ft8/ft8_params.f90`, `lib/ft4/ft4_params.f90`, `doc/user_guide/en/protocols.adoc`
(table "Parameters of Slow Modes"), `Modulator/Modulator.cpp` (`startAt`).

The steps, in order:

1. FT4 only: add the scrambling vector `rvec` to the 77 bits (section 2.2).
2. Compute the 14-bit checksum and append it: 91 bits (section 2.3).
3. Compute 83 parity bits from the 91 bits and append them: the codeword of 174 bits
   (section 2.4).
4. Cut the codeword into groups of 3 bits (FT8) or 2 bits (FT4) and map each group to a tone
   by a Gray map (section 2.5).
5. Put the sync patterns (Costas arrays) around the data tones: the frame (section 2.6).
6. Make the audio: continuous-phase frequency shift keying with Gaussian smoothing and a ramp
   at both ends (section 2.7).
7. Start the audio at the right time in the period (section 2.8).

| Figure | FT8 | FT4 |
|---|---|---|
| Payload, checksum, code | 77 bits, CRC-14, LDPC (174, 91) | the same |
| Scrambling with `rvec` | no | yes |
| Bits per tone, tones | 3, 8 (tones 0 to 7) | 2, 4 (tones 0 to 3) |
| Data symbols | 58 | 87 |
| Sync symbols | 21 (3 Costas arrays of 7) | 16 (4 Costas arrays of 4) |
| Ramp symbols | 0 | 2 (one at each end) |
| Symbols sent | 79 | 105 |
| Symbol length `T` | 1920/12000 = 0.160 s | 576/12000 = 0.048 s |
| Keying rate 1/`T` | 6.25 baud | 20.8333 baud |
| Tone spacing | 6.25 Hz | 20.8333 Hz |
| Bandwidth (tones × spacing) | 50.0 Hz | 83.3 Hz |
| Gaussian BT | 2.0 | 1.0 |
| Ramp | 20 ms (`T/8`) at each end, inside the first and last symbol | 48 ms (`T`), the whole ramp symbol at each end |
| Transmission length | 79 × 0.160 = 12.64 s | 105 × 0.048 = 5.04 s |
| Period | 15 s | 7.5 s |
| Audio start in the period (WSJT-X) | 0.5 s | 0.3 s |

### 2.2 FT4 only: the scrambling vector `rvec`

Source: `lib/ft4/genft4.f90` (`rvec`, `ft4_scramble`, `ft4_tones_from_77bits`); QEX
Appendix A.

FT4 adds the fixed 77-bit vector `rvec` to the 77 bits, bit by bit, modulo 2 (exclusive or),
before the checksum. The checksum, the parity bits and the tones are then made from the
scrambled bits. FT8 does not scramble. A receiver removes the scrambling by the same exclusive
or after decoding.

`rvec`, bit 1 first:

```
01001010010111101000100110110100101100001000101001111001010101011011111000101
```

The vector keeps an FT4 message with many zero bits (such as a CQ) from making long runs of
the same tone. QEX prints the same 77 bits.

### 2.3 The 14-bit checksum (CRC-14)

Source: `lib/ft8/encode174_91.f90`, `lib/crc14.cpp` (`crc14`), `lib/crc.f90`,
`lib/ft8/chkcrc14a.f90`, `lib/ft8/get_crc14.f90`; QEX section 3.

Input: the 77 bits (FT4: the scrambled bits). Output: 14 bits. The polynomial is

```
g(x) = x^14 + x^13 + x^10 + x^9 + x^8 + x^6 + x^4 + x^2 + x + 1
```

As a number with the x^14 term this is `0x6757` (binary `110011101010111`); without it it is
`0x2757`. The initial value is 0. There is no bit reflection and no final exclusive or.

1. Append 5 zero bits to the 77 bits: 82 bits.
2. Read the 82 bits as the coefficients of a polynomial, bit 1 as the highest power.
3. Multiply by x^14 (append 14 more zero bits) and divide by g(x) modulo 2.
4. The remainder, 14 bits with the highest power first, is the checksum.
5. Bits 78 to 91 of the 91-bit word are the checksum, highest power first.

WSJT-X does it with bytes. It writes the 77 bits and 3 zero bits into 10 bytes (bit 1 is the
most significant bit of byte 1), adds 2 zero bytes, and divides all 96 bits by g(x) (Boost
`augmented_crc<14, 0x2757>`). The 96 bits are the 77 bits and 19 zero bits, so the result is
that of steps 1 to 4.

The 5 zero bits matter: without them the checksum of the example in section 2.10 is
`00011000101100` instead of `00101100101110`. QEX says the same: "zero-extended from 77 to
82 bits", polynomial 0x6757, initial value zero.

### 2.4 The LDPC code (174, 91)

Source: `lib/ft8/encode174_91.f90`, `lib/ft8/ldpc_174_91_c_generator.f90`,
`lib/ft8/ldpc_174_91_c_parity.f90`; QEX section 3.

The code is systematic. Let `w` be the 91-bit word (77 bits and checksum) and `G` the
generator matrix of 83 rows and 91 columns of 0 and 1.

1. Parity bit `i` (`i` = 1 to 83) is the sum modulo 2 of `G[i][j] · w[j]` over `j` = 1 to 91.
2. The codeword `c` is `w` (bits 1 to 91) followed by parity bits 1 to 83 (bits 92 to 174).

FT8 and FT4 use the same code and the same tables.

#### The generator matrix: files and format

- Pinned copy `generator.dat`: text. A header in words, then an empty line, then 83 lines of
  exactly 91 characters `0` or `1`. Line `i` of these is row `i` of `G`; character `j` is
  `G[i][j]`. A program may skip every line that is not 91 characters of `0` and `1`.
- WSJT-X's copy, `ldpc_174_91_c_generator.f90`: a list `g(83)` of 83 strings of 23
  hexadecimal digits. String `i` is row `i`. Hex digit `k` (`k` = 1 to 22) holds columns
  `4k-3` to `4k`, most significant bit first. Digit 23 holds columns 89 to 91 in its three
  high bits; its lowest bit is not used and is 0.

#### The parity-check matrix: files and format

The encoder does not need it. It checks a codeword: `c` is a codeword exactly when each of the
83 checks sums to 0 modulo 2. Each codeword bit is in 3 checks; each check holds 6 or 7 bits.

- Pinned copy `parity.dat`: text. A header of 8 lines in words, an empty line, then 174 lines
  of 3 integers separated by blanks. Line `n` of these belongs to codeword bit `n`; its three
  integers are the numbers (1 to 83) of the checks that contain bit `n`.
- WSJT-X's copy, `ldpc_174_91_c_parity.f90`: `Mn` is the same list (174 groups of 3 check
  numbers). `Nm` is the inverse: 83 groups of 7 bit numbers (1 to 174), one group per check,
  with 0 in the seventh place when the check has 6 bits. `nrw` gives the number of bits of
  each check. `ncw=3` is the number of checks per bit.

`parity.dat` equals `Mn`, and `Nm` and `nrw` agree with it (checked by program). The file
`ldpc_174_91_c_colorder.f90` is used by no routine at the commit and plays no part in this
code.

### 2.5 From code bits to tones

Source: `lib/ft8/genft8.f90` (`ft8_tones_from_77bits`), `lib/ft4/genft4.f90`
(`ft4_tones_from_77bits`); QEX section 4, table 3.

#### FT8: 3 bits per tone

The 174 bits give 58 data symbols. Data symbol `k` (`k` = 1 to 58) takes codeword bits
`3k-2`, `3k-1`, `3k`, the first as the most significant: index =
4·c[3k-2] + 2·c[3k-1] + c[3k]. The tone is the Gray map of the index:

| Index (bits) | 0 (000) | 1 (001) | 2 (010) | 3 (011) | 4 (100) | 5 (101) | 6 (110) | 7 (111) |
|---|---|---|---|---|---|---|---|---|
| FT8 tone | 0 | 1 | 3 | 2 | 5 | 6 | 4 | 7 |

#### FT4: 2 bits per tone

The 174 bits give 87 data symbols. Data symbol `k` (`k` = 1 to 87) takes codeword bits
`2k-1` and `2k`, the first as the most significant: index = 2·c[2k-1] + c[2k].

| Index (bits) | 0 (00) | 1 (01) | 2 (10) | 3 (11) |
|---|---|---|---|---|
| FT4 tone | 0 | 1 | 3 | 2 |

In both maps the bit groups of neighbouring tones differ in one bit. QEX table 3 gives the same
maps, written from tone to bits.

### 2.6 Sync patterns and the frame

Source: `lib/ft8/genft8.f90` (`icos7`), `lib/ft4/genft4.f90`, `lib/ft4/ft4_params.f90`,
`lib/ft4/gen_ft4wave.f90`; QEX section 4.

#### FT8: 79 symbols

The FT8 Costas array is `3 1 4 0 6 5 2`. It stands three times.

| Symbols (1 to 79) | Content |
|---|---|
| 1 to 7 | Costas `3 1 4 0 6 5 2` |
| 8 to 36 | data symbols 1 to 29 |
| 37 to 43 | Costas `3 1 4 0 6 5 2` |
| 44 to 72 | data symbols 30 to 58 |
| 73 to 79 | Costas `3 1 4 0 6 5 2` |

#### FT4: 103 tone symbols and 2 ramp symbols

FT4 uses four different Costas arrays of 4 tones:

| Name | Tones |
|---|---|
| S1 | `0 1 3 2` |
| S2 | `1 0 2 3` |
| S3 | `2 3 1 0` |
| S4 | `3 2 0 1` |

WSJT-X keeps the 103 tone symbols in an array (`itone`, symbols 1 to 103). The transmission
adds one ramp symbol R before and after them: 105 symbols. R has tone 0 (section 2.7).

| Symbol sent (1 to 105) | Tone symbol (1 to 103) | Content |
|---|---|---|
| 1 | - | R |
| 2 to 5 | 1 to 4 | S1 |
| 6 to 34 | 5 to 33 | data symbols 1 to 29 |
| 35 to 38 | 34 to 37 | S2 |
| 39 to 67 | 38 to 66 | data symbols 30 to 58 |
| 68 to 71 | 67 to 70 | S3 |
| 72 to 100 | 71 to 99 | data symbols 59 to 87 |
| 101 to 104 | 100 to 103 | S4 |
| 105 | - | R |

### 2.7 The waveform

Source: `lib/gfsk_pulse.f90`, `lib/ft8/gen_ft8wave.f90`, `lib/ft4/gen_ft4wave.f90`,
`lib/ft8/ft8sim.f90`, `lib/ft4/ft4sim.f90`, `widgets/mainwindow.cpp` (`guiUpdate`, `transmit`,
`setXIT`), `Modulator/Modulator.cpp` (`readDataAt`), `Audio/soundout.cpp`; QEX section 5.

#### The signal (what the protocol needs)

The signal is continuous-phase frequency shift keying with modulation index 1: tone `b` lies
`b/T` above tone 0. The frequency moves from tone to tone along a Gaussian-smoothed pulse. The
phase is continuous. The amplitude is constant except for the ramps.

Let `t` be the time from the start of the transmission (FT8: the start of the first Costas
symbol; FT4: the start of the first R), `D` the length of the transmission (79·`T` or
105·`T`), and `b_k` the tone of symbol `k` sent (section 2.6; in FT4 `b_1 = b_105 = 0`, the
two R). `f0` is the audio frequency of tone 0: the frequency at which the signal is said to
be. With the radio in upper sideband, tone 0 is sent at the dial frequency plus `f0`.

The Gaussian pulse, with `τ` in symbol lengths and `κ = π·sqrt(2/ln 2) = 5.336446...`:

```
g(τ) = ( erf(κ·BT·(τ + 0.5)) - erf(κ·BT·(τ - 0.5)) ) / 2
```

Its area is 1 symbol. BT is 2.0 for FT8 and 1.0 for FT4.

The frequency, the phase and the samples:

```
f(t) = f0 + (1/T) · Σ_k  b_k · g(t/T - (k - 0.5))
φ(t) = 2π · ∫ f(u) du   from u = 0 to t
x(t) = A(t) · sin φ(t)   for 0 ≤ t < D
```

The sum runs over the symbols sent. FT8 (WSJT-X) adds two dummy symbols to the sum, `k = 0`
with `b_0 = b_1` and `k = 80` with `b_80 = b_79`; they keep the frequency of the first and the
last symbol flat up to the ends. FT4 has no dummy symbols: its R symbols carry the tails of
the pulses of their neighbours.

The ramp `A(t)`, with `L` = `T/8` (FT8, 20 ms) or `T` (FT4, 48 ms):

```
A(t) = (1 - cos(π·t/L)) / 2             for 0 ≤ t < L
A(t) = 1                                for L ≤ t < D - L
A(t) = (1 + cos(π·(t - D + L)/L)) / 2   for D - L ≤ t < D
```

The ramp down is the mirror of the ramp up about the end `D`. In FT8 the ramps lie inside the
first and the last Costas symbol; in FT4 they fill the two R. QEX section 5 gives the same FT8
ramp, `0.5·(1 - cos(8πt/T))` for `0 ≤ t ≤ T/8`, used in reverse at the end, and the same
raised cosine over 48 ms for FT4.

A signal made this way, at any sample rate, is what other stations decode. The initial phase,
the sample rate and the amplitude are free.

#### How WSJT-X makes the samples

WSJT-X samples `x(t)` at the sample rate `fs` with `N = fs·T` samples per symbol:

- The transmitter uses `fs` = 48000 Hz: `N` = 7680 (FT8) and 2304 (FT4). `ft8sim` and
  `ft4sim` use 12000 Hz: `N` = 1920 and 576. a8 makes the FT8 waveform at 200 Hz: `N` = 32
  (3.5.11). `N` and `N/8` are whole numbers at all these rates, so no rounding happens. The audio
  sent has no other rate: the audio output is opened at 48000 Hz, 16 bits, and fails if the device
  does not take that format.
- Sample `n` (`n` = 0 to `M-1`, `M` = 79·`N` or 105·`N`) is `x[n] = A(n/fs) · sin φ_n` with
  `φ_0 = 0` and `φ_(n+1) = φ_n + 2π·f((n+1)/fs)/fs`: the step from sample `n` to sample `n+1`
  uses the frequency at the time of sample `n+1`.
- Only the 3 nearest pulses enter `f`: terms with `t/T - (k - 0.5)` outside the interval
  (-1.5, 1.5] are left out. There `g` is below 10^-13.
- So the first sample of both modes is 0, the samples lie between -1 and +1, and the last
  sample, `M-1`, is not yet 0 (A reaches 0 at `t = D`, the sample after the end).
- The transmission is `M` samples: FT8 606720 at 48000 Hz (151680 at 12000 Hz), 12.64 s;
  FT4 241920 at 48000 Hz (60480 at 12000 Hz), 5.04 s.

The code does this with an array of phase steps, which gives the same samples: the pulse is
sampled once as `p[m] = g((m + 1 - 1.5·N)/N)` for `m` = 0 to `3N-1`; tone symbol `j` adds
`(2π/N)·b·p[m]` to step `(j-1)·N + m`, where `b` is its tone; FT8 adds
`(2π/N)·b_1·p[N+m]` to step `m` and `(2π/N)·b_79·p[m]` to step `79·N + m` for `m` = 0 to
`2N-1` (the dummy symbols); every step gets `2π·f0/fs`; the phase then takes the steps in
order from position `N` (FT8, which so skips the first dummy symbol) or from position 0 (FT4).
Here `j` counts the FT8 symbols 1 to 79 and the FT4 tone symbols 1 to 103 (without R).

`f0` in WSJT-X is its Tx audio frequency less its split offset XIT. In split operation WSJT-X
moves the transmit dial frequency by XIT = (Tx frequency rounded down to a multiple of 500 Hz)
− 1500 Hz and lowers `f0` by the same amount, so tone 0 stays at the same radio frequency.

#### Numerics of WSJT-X's own samples

A signal that other stations decode needs none of this. The decoder needs two of these points,
because its subtraction (3.5.9, 3.6.7) and a8 (3.5.11) make the waveform with them: the single
precision in its order and, in FT8, the table of 65536 entries with the truncated index. How the
phase is rounded decides which weak signals are decoded beside a strong one.

- The transmitter sends `qRound(32767 · x[n])` as signed 16-bit samples; its level control then
  scales the audio. `x[n]` is single precision and the product is double, so a half occurs
  only for `x[n]` = ±0.5 exactly. Qt 5's `qRound` rounds a half upward (16383.5 gives 16384,
  -16383.5 gives -16383); this is from Qt's documentation, not from the commit.
- The transmitter plays sample positions 0 to `M` of its buffer, one more than the
  transmission. That buffer is shared by all modes; the wave routines clear and write only their
  first `M` samples. Position `M` holds 0 when the program has made no longer waveform since it
  started; otherwise it holds a sample left by that waveform (for example, after an FT8
  transmission the extra sample of an FT4 transmission is sample 241920 of the FT8 wave, up to
  full scale).
- All of WSJT-X's wave arithmetic is single precision, in this order: `2π` = `8·atan(1.0)`;
  `dt = 1/fs`; the pulse argument `(i - 1.5·N)/N` with `i` = `m+1`; inside `g`,
  `(κ·BT)·(τ ± 0.5)`; the peak step `(2π·1)/N`; for each tone symbol, step += `(peak·p[m])·b`;
  for the FT8 dummy symbols, step += `(peak·b)·p[m]`; then step += `(2π·f0)·dt`; then the
  phase is kept as `φ = mod(φ + step, 2π)` after each sample; the ramp factor is
  `(1 ∓ cos((2π·i)/(2·L)))/2`.
- The transmitter computes sine and cosine directly, and so does the complex waveform of
  `gen_ft4wave.f90`, which `ft4sim` and the FT4 subtraction use. The complex waveform of
  `gen_ft8wave.f90`, which `ft8sim`, the FT8 subtraction and a8 use, takes them from a table of
  65536 entries: entry `i` (`i` = 0 to 65535) is `(cos, sin)` of `(i·2π)/65536`, and the index of
  phase `φ` is `(φ·65536)/2π`, truncated toward zero. The code does not guard an index of 65536;
  it did not occur in the example.
- `ft8sim` writes the imaginary part of its complex wave (`sin`); `ft4sim` writes the real
  part (`cos`).

### 2.8 Timing in the period

Source: `widgets/mainwindow.cpp` (`on_actionFT8_triggered`, `on_actionFT4_triggered`,
`guiUpdate`), `Modulator/Modulator.cpp` (`startAt`), `TxStartPolicy.hpp`,
`helper_functions.cpp` (`tx_duration`), `lib/ft8_decode.f90`, `lib/ft4_decode.f90`,
`lib/ft4/ft4sim.f90`; QEX section 8.

- Period length `P`: FT8 15 s, FT4 7.5 s. Periods are counted from 00:00:00 UTC: period
  number `n = floor(s/P)`, with `s` the seconds since 00:00:00 UTC.
- Even and odd: period `n` is even when `n` is even. FT8 even periods start at 00 and 30
  seconds of each minute, odd ones at 15 and 45. FT4 even periods start at 0, 15, 30 and 45
  seconds, odd ones at 7.5, 22.5, 37.5 and 52.5. The two stations of a contact transmit in
  periods of opposite parity. WSJT-X's choice "Tx even/1st" selects the even periods.
- Nominal start: in FT8 the first sample (the start of the first Costas symbol) is 0.5 s after
  the start of the period. WSJT-X's FT8 decoder reports DT = 0 for a signal that starts there.
  QEX names 0.5 s after the start as the nominal start time.
- WSJT-X's FT4 transmitter starts the audio (the first R) 0.3 s after the start of the period,
  so S1 starts at 0.348 s and the audio ends at 5.34 s. WSJT-X's FT4 decoder and `ft4sim`
  take DT = 0 as S1 starting at 0.5 s. An FT4 signal from WSJT-X with an exact clock and no
  audio delay is therefore reported near DT = -0.15 s.
- How the start is made exact: the transmitter reads the clock in whole milliseconds and takes
  `ms`, the milliseconds since the start of the current period. If `ms` is below the delay
  (500 for FT8, 300 for FT4), it first sends `48·(delay - ms)` zero samples.
- Late start: if `ms` is at or above the delay, it skips the first `48·(ms - delay)` samples
  of the transmission and sends the rest. The signal keeps its nominal timing but loses its
  beginning, ramp included. WSJT-X starts a transmission only while less than 0.75 of the
  period has passed.
- DT on the sending side: DT is the time of the signal against its nominal start, as the
  receiver measures it. The sender's clock error and audio delays add to it; the signal carries
  no time stamp. WSJT-X makes no correction of its own.
- WSJT-X keeps the transmitter keyed until 1.0 + 12.64 s (FT8) or 1.0 + 5.04 s (FT4) after the
  start of the period; the audio has ended before.

### 2.9 What is the protocol and what is WSJT-X's choice

Every station must do the same in these points (a receiver relies on them):

- `rvec` (FT4), the checksum, the code and its tables, the order of all bits.
- The Gray maps, the Costas arrays, the frame, the number of symbols.
- The keying rate, the tone spacing (modulation index 1), continuous phase, tone 0 at the
  stated audio frequency.
- The period lengths and the nominal start of the signal in the period.

QEX also defines the Gaussian pulse with its BT and the ramps (the continuous form of section
2.7); they shape the spectrum, and a receiver does not depend on their sample-level details.

WSJT-X's own choices (another program may differ and still be decoded):

- The sample rate (48000 Hz on the air, 12000 Hz in the simulators) and the sampling rule of
  section 2.7 (frequency at the end of each step, pulses cut at ±1.5 symbols).
- The FT8 dummy symbols at both ends.
- Initial phase 0; `sin` in the transmitter and `ft8sim`, `cos` in `ft4sim`.
- Single precision, the phase table of FT8's complex waveform, the amplitude 32767 and its
  rounding.
- The FT4 audio start at 0.3 s; the late-start rule.

### 2.10 Worked example: "CQ K1ABC FN42"

Source: `fixtures/transmit/ft8code-vectors.json` and `fixtures/transmit/ft4/ft4sim-vectors.json`
(WSJT-X 3.3.0-beta5), their first vector; the WAV files named below.

Both modes start from the same 77 bits:

```
00000000000000000000000000100000010011011110111100011010100010100001100110001
```

#### FT8

Checksum input, 82 bits (the 77 bits and 5 zeros):

```
0000000000000000000000000010000001001101111011110001101010001010000110011000100000
```

Checksum: `00101100101110`.

Parity bits 92 to 174:

```
10101000001001000110111100001111000000111010010110111110100110100100001010010100110
```

The 174-bit codeword (the 77 bits, the checksum, the parity bits):

```
000000000000000000000000001000000100110111101111000110101000101000011001100010010110010111010101000001001000110111100001111000000111010010110111110100110100100001010010100110
```

Some data symbols by hand:

- FT8 data symbol 9: bits 25 to 27 = `001`, index 1, tone 1.
- FT8 data symbol 12: bits 34 to 36 = `100`, index 4, tone 5.
- FT8 data symbol 13: bits 37 to 39 = `110`, index 6, tone 4.
- FT8 data symbol 30: bits 88 to 90 = `111`, index 7, tone 7.

The 79 tones (Costas, data symbols 1 to 29, Costas, data symbols 30 to 58, Costas):

```
3140652 00000000100547670460602153343 3140652 73601104751700733474545513354 3140652
```

#### FT4

The 77 bits after the exclusive or with `rvec`:

```
01001010010111101000100110010100111111010110010101100011110111111010011110100
```

Checksum of these bits: `11101001100100`.

The 174-bit codeword (scrambled bits, checksum, parity bits):

```
010010100101111010001001100101001111110101100101011000111101111110100111101001110100110010011101110000111010001011010111011110111000111000000001110001000011101010110101101000
```

Some data symbols by hand:

- FT4 data symbol 1: bits 1 to 2 = `01`, index 1, tone 1.
- FT4 data symbol 3: bits 5 to 6 = `10`, index 2, tone 3.
- FT4 data symbol 7: bits 13 to 14 = `11`, index 3, tone 2.

The 103 tone symbols (S1, data symbols 1 to 29, S2, data symbols 30 to 58, S3, data symbols
59 to 87, S4); the transmission adds R (tone 0) before and after:

```
0132 10331123303131102221131113022 1023 12233123312102031212002330321 2310 12123230230001201002333211330 3201
```

#### The samples

`ft8sim "CQ K1ABC FN42" 1500.0 0.0 0 0 1 99` and the same `ft4sim` command (no noise, no
fading) write mono 16-bit WAV files at 12000 Hz with a 44-byte header:

- `fixtures/transmit/ft8sim-cq-k1abc-fn42-1500.wav`: 180000 samples (15 s, the length of
  `ft8sim`'s buffer). The transmission fills samples 6000 to 157679 (it starts at 0.5 s).
- `fixtures/transmit/ft4/ft4sim-cq-k1abc-fn42-1500.wav`: 72576 samples (21 × 3456, the
  length of `ft4sim`'s buffer). The first R starts at sample 5424 and S1 at sample 6000
  (0.5 s); the transmission ends at sample 65903.
- All other samples are 0. Both programs scale by a factor computed from the data,
  32766.9 / (largest absolute value of the wave), and round with Fortran `nint` (a half away
  from zero).

Samples made by section 2.7 in double precision, with `f0` = 1500 Hz, placed and scaled the
same way, agree with the files:

| File | Largest difference | RMS difference | Correlation |
|---|---|---|---|
| FT8 (`sin`) | 76 of 32767 | 32.7 | 0.9999988 |
| FT4 (`cos`) | 9 of 32767 | 2.6 | 0.99999999 |

The difference grows slowly along the transmission: it is the phase error of WSJT-X's single
precision. Made with the single-precision order of section 2.7 (and, for FT8, the phase table),
the samples agree to 4 (FT8) and 1 (FT4) of 32767. Single precision in the phase alone, with
the steps computed in double precision, still leaves 70 (FT8).

## 3. Decoding: from the audio of a period to the messages

The protocol does not fix a decoder. Any program that recovers the 77 bits of a transmission
decodes it correctly. This part therefore has two layers:

- **3.1** says what every decoder must do. This follows from the protocol (parts 1 and 2).
- **3.2 to 3.6** describe how WSJT-X decodes, step by step, with its figures. This is WSJT-X's
  choice. A coder follows it unless he has a reason not to, because it is the proven way and it
  gives WSJT-X's results.
- **3.7** says how a decoder is compared with WSJT-X.

All sources are WSJT-X at commit `0f7d5928449ec747c3d1f6da1306f8c94404c3a9` (WSJT-X
3.3.0-beta4). Each section starts with a "Source:" line: file, routine and lines at that commit.

**Counting.** Symbols, codeword bits, message bits, passes, stages, steps, spectra, list
positions and the candidate messages of a7 and a8 count from 1. Samples, FFT bins, tones,
lags and the points of a reference waveform count from 0: sample 0 is the first sample of the
period, bin i of an FFT of N points is the frequency i·(sample rate)/N. Where a section counts
otherwise, it says so.

Names used in this part:

| Name | Meaning |
|---|---|
| `dd` | the audio of one period as real numbers: the 16-bit samples at 12000 Hz, not scaled |
| `nfa`, `nfb` | lowest and highest audio frequency searched (Hz) |
| `nfqso` | the receive frequency of the operator (Hz) |
| `nftx` | the transmit frequency of the operator (Hz) |
| `ndepth` | decode depth: 1 = Fast, 2 = Normal, 3 = Deep |
| `nQSOProgress` | the step of the contact, 0 to 5 (3.5.7) |
| `ncontest` | the contest or special mode, 0 to 7 (3.5.7) |
| `nzhsym` | FT8 decode stage: the number of blocks of 3456 samples (0.288 s) received (3.2.2) |
| LLR | soft value of one codeword bit. In WSJT-X a **positive** value means bit **1** |
| BP | belief propagation, the iterative decoder of the code |
| OSD | ordered-statistics decoding |
| AP | a-priori decoding: some message bits are assumed known |

FFTs in this part are FFTW's: not normalized; "forward" uses exp(−2πi·kn/N), "backward" uses
exp(+2πi·kn/N). A real forward FFT of N samples gives the bins 0 to N/2.
(Source: `lib/four2a.f90`.)

### 3.1 What every decoder must do

#### 3.1.1 What the decoder looks for

Source: `lib/ft8/ft8b.f90` lines 198–256; `lib/ft4_decode.f90` lines 315–336, 445;
`lib/ft4/get_ft4_bitmetrics.f90`.

A transmission carries one codeword of the (174,91) LDPC code of part 2: 77 message bits, 14
checksum bits, 83 parity bits. The decoder looks for that codeword in the data symbols.

**FT8.** The 79 symbols are Costas array, 29 data symbols, Costas array, 29 data symbols,
Costas array (part 2). Each data symbol carries 3 codeword bits through the tone map of part 2:

| Symbols | Codeword bits |
|---|---|
| 8 to 36 | 1 to 87, three per symbol; symbol 8 carries bits 1, 2, 3 |
| 44 to 72 | 88 to 174 |

The first bit of the three is the most significant bit of the 3-bit value; the tone is that
value mapped through the Gray map `0,1,3,2,5,6,4,7` of part 2.

**FT4.** The 103 symbols between the ramp-up and ramp-down symbols are Costas array (4),
29 data, Costas (4), 29 data, Costas (4), 29 data, Costas (4) (part 2). Each data symbol
carries 2 bits, Gray map `0,1,3,2`:

| Symbols (1 to 103, ramps not counted) | Codeword bits |
|---|---|
| 5 to 33 | 1 to 58 |
| 38 to 66 | 59 to 116 |
| 71 to 99 | 117 to 174 |

In FT4 the 77 message bits are XORed with the 77-bit vector `rvec` before the checksum and
the code are applied (part 2). The decoder XORs the first 77 decoded bits with `rvec` again to
get the message bits of part 1.

#### 3.1.2 When a decode holds

Source: part 2; `lib/ft8/decode174_91.f90` lines 66–89.

A decode holds only when both are true:

1. The 174 bits are a codeword: all 83 parity checks of the code are satisfied (part 2 names
   the parity-check table).
2. The 14-bit checksum of part 2, computed over the 77 message bits, equals bits 78 to 91.

These two tests are what the protocol demands. They do not stop every false decode: WSJT-X
adds the tests of 3.1.3, and a decoder that wants WSJT-X's results applies them too.

#### 3.1.3 What WSJT-X demands besides

Source: `lib/ft8/ft8b.f90` lines 189–196, 457–502; `lib/ft4_decode.f90` lines 315–322,
443–448; `lib/ft4/get_ft4_bitmetrics.f90` lines 44–66.

WSJT-X rejects some codewords that pass 3.1.2. These tests are WSJT-X's choice, not the
protocol.

| Test | FT8 | FT4 |
|---|---|---|
| Hard sync, by symbols: the strongest tone of each Costas symbol is the expected tone | more than 6 of 21 (Deep, first pass), more than 7 (Deep, later passes), more than 8 (Fast, Normal) | at least 8 of 16 |
| Hard sync, by bits: the hard decisions of the Costas bits are the expected bits | – | at least 20 of 32 |
| Hard errors (3.4.1: for a BP result against the channel LLRs, for an OSD result against the BP sums) | 0 to 36 | any value ≥ 0 |
| All-zero result | reject the all-zero codeword | reject when the 77 decoded bits (before the XOR with `rvec`) are all zero |
| Message type (i3, n3 of part 1) | reject i3 > 5; reject i3 = 0 with n3 > 6; reject i3 = 0 with n3 = 2 | no test |
| Unpacking (part 1) | must succeed | must succeed |
| Contest-only messages | when `ncontest` = 0, reject an i3 = 1, 2 or 3 message whose text contains `/R` or starts with `TU; ` | no test |
| Weak and badly synchronized | reject when the hard sync count is 10 or less and the SNR (3.5.8) is below −25 dB | no test |

#### 3.1.4 What a decode is

Source: `lib/decoder_callbacks.f90` `ft8_decoded` lines 611–633, `ft4_decoded` lines 739–756;
`doc/user_guide/en/make-qso.adoc` line 31.

A decode is the 77 message bits (and so the message text of part 1) of one transmission,
together with values WSJT-X computes from the signal:

| Value | Unit | Meaning |
|---|---|---|
| SNR | dB, integer | signal-to-noise ratio; WSJT-X's guide refers it to a noise bandwidth of 2500 Hz |
| DT | s | start of the signal minus its nominal start, 0.5 s after the start of the period (part 2) |
| Frequency | Hz | audio frequency of tone 0 |
| AP type | 0 to 8 | 0 = no a-priori information; otherwise the type of 3.5.7, 3.5.10, 3.5.11, 3.6.5 |
| Quality | – | 1 − (hard errors + dmin)/60; used for the `?` mark |
| Sync | – | the candidate's sync value; written to the file `decoded.txt` |

WSJT-X prints a decode with the Fortran format `(i6.6,i4,f5.1,i5,' ~ ',1x,a37,1x,a2)` for FT8
and the same with `' + '` for FT4. Column by column:

```text
columns  1-6   UTC hhmmss, 6 digits with leading zeros
columns  7-10  SNR, integer, right-aligned in 4 columns
columns 11-15  DT, right-aligned in 5 columns, 1 decimal
columns 16-20  frequency, nint(freq), right-aligned in 5 columns
columns 21-23  " ~ " (FT8) or " + " (FT4)
column  24     one blank
columns 25-61  the message, 37 columns, padded with blanks
column  62     one blank
columns 63-64  the mark: "a" and the AP type (for example "a1"), or two blanks
```

When the AP type is not 0 and the quality is below 0.17, the character `?` replaces column 37
of the message field (column 61 of the line).

### 3.2 How WSJT-X calls its decoders

Source: `lib/decoder.f90` `multimode_decoder_core` lines 52–61; `lib/decoder_engine.f90`
`decode_attempt`, `run_ft4_attempt`, `engine_host_decode`; `lib/ft8_engine_kernel.f90`
`run_ft8_kernel`; `lib/jt9.f90`; `lib/jt9a.f90`.

The window of WSJT-X and the program `jt9` (for WAV files) hand FT8 and FT4 to a decoder
engine, which calls the FT8 decoder (`lib/ft8_decode.f90`) or the FT4 decoder
(`lib/ft4_decode.f90`). The window runs the decoder as a separate process (`jt9` in shared-memory
mode, `jt9a`).

#### 3.2.1 The parameters of a decode

Source: `widgets/mainwindow.cpp` `MainWindow::decode` lines 5258–5642;
`lib/decoder_engine.f90` lines 222–225, 516–559, 1600–1603; `lib/ft8_engine_kernel.f90`
lines 160–163, 235–244; `lib/jt9_params_init.f90` lines 56–72, 120–123; `lib/jt9.f90`
lines 45–47, 136–137.

| Parameter | FT8 | FT4 | Value in the window |
|---|---|---|---|
| audio | 180000 samples (15 s) | 72576 samples (6.048 s) | the period buffer (3.2.2) |
| valid samples | the samples received so far in the period | same | 3.2.2 |
| UTC | hhmmss of the start of the period: the PC clock at the call, truncated to a multiple of the period | same | |
| `nfa`, `nfb` | 0 ≤ `nfa` ≤ `nfb` ≤ 6000; `nfa` > `nfb` means no decode | same | the waterfall's range |
| `nfqso`, `nftx` | both | `nfqso` only | receive and transmit frequency |
| `ndepth` | 1 to 3 | 1 to 3 | Fast, Normal, Deep |
| `nQSOProgress` | 0 to 5 | 0 to 5 | the step of the auto-sequencer |
| `ncontest` | 0 to 7 | same | the special operating activity; NA VHF, WW Digi and ARRL Digi are all sent as 1, so the window never sends 5 |
| MyCall, DxCall | yes | yes | |
| DxGrid | yes (for a8) | – | |
| AP on | yes | – (FT4 uses AP at depth 2 and 3, except when `ncontest` ≥ 6) | "Enable AP" |
| CQ-only AP | yes | yes | automatic: true when the last transmission was more than 300 s ago or there was none; false for WAV files |
| `napwid` (Hz) | yes | – (fixed 50 Hz) | 50; `jt9` uses 75 |
| `nzhsym` | 41, 47 or 50 | – | 3.2.2 |
| decode again | at `nfqso` | – | double-click |

The window also sets `nfb` = 1000 Hz in Hound mode when "Rx All Freqs" is off and SuperFox is
off, and `nfqso` = 200 Hz in Fox mode. With "Decode after EME delay" the FT8 decoder drops the
first 2 s of the audio and adds 2.0 s to the reported DT.

`jt9` without options uses: depth 1, `nfa` 200 Hz, `nfb` 4000 Hz, `nfqso` 1500 Hz, AP on,
`nQSOProgress` 0, MyCall `K1ABC`, DxCall `W9XYZ`, DxGrid `EN37` (the value `b` makes a call
blank).

No decode happens when the RMS of the audio is below 0.5: for FT8 over the 180000 samples, for
FT4 over 180000 samples of which only 72576 can be non-zero; FT4 also needs a non-zero sample.
The decoders have no cancel flag. FT8 has time limits (3.5.13); the window restarts a decoder
that shows no progress (3.2.3).

#### 3.2.2 Live audio: the period and the calls

Source: `widgets/mainwindow.cpp` `dataSink` lines 2563–2932, `fixStop` lines 2498–2541,
`monitor` lines 3567–3624, `guiUpdate` lines 7762–7944 and 8318–8356, `stopTx` lines
8943–8996, `transmitDisplay` lines 13620–13630, `on_actionFT8_triggered` lines
11396–11435, `on_actionFT4_triggered` lines 11342–11365, `initializeFFT` lines
10830–10836; `widgets/mainwindow_slots.cpp` `requestTxStop` lines 658–685;
`widgets/mainwindow.h` lines 1104–1105; `widgets/mainwindow_settings.cpp` lines 452,
532–534, 572–573; `helper_functions.cpp` `tx_duration` lines 3–7; `Audio/soundin.cpp`
`suspend` and `resume` lines 161–189; `Detector/Detector.cpp` `reset`, `clear` and
`resetPeriodBuffer` lines 204–226, `writeData` lines 228–343; `ReceiveAudio.hpp` lines
60–67; `Audio/AudioStreamClock.hpp`; `lib/symspec.f90` lines 40–85; `DecoderIpc.cpp`
lines 99–100; `main.cpp` lines 855–872.

**Collecting the audio:**

1. The sound card delivers 48000 Hz; WSJT-X decimates it by 4 with its filter `fil4`. (With
   the setting "Disable input resampling" the input is taken at 12000 Hz.)
2. The period is cut on the **PC clock**. For each chunk of input WSJT-X takes the time now:
   the arrival time on the PC clock, or, when the audio stream supplies capture times on the
   system clock, the capture time. It computes the offset in the period:
   (milliseconds of the day) mod (period in ms), with 15000 ms for FT8 and 7500 ms for FT4. So
   FT8 periods begin at the seconds 0, 15, 30, 45 of the PC clock, FT4 periods every 7.5 s
   from 0.
3. When the offset is smaller than for the previous chunk, a new period has begun. The period
   buffer is reset: its samples are set to 0, its sample count to 0, and a new input starts. The
   input samples that were waiting for a full block are discarded. The whole chunk that arrived
   after the boundary goes into the new period from sample 0.
4. The input is decimated in blocks; each block gives 3456 samples at 12000 Hz (half of 6912,
   for both modes). Each block is appended to the period buffer, and the window is told the
   number of samples k now in the buffer.
5. The window counts the blocks: the step count is 0 while k < 2048, starts again at 1 when k is
   smaller than at the last block (a new period), and grows by 1 per block. So the step count is
   k/3456 when no audio is lost.

Consequences: sample 0 of a period is the first sample that arrived (or was captured) after the
boundary on the PC clock, or after the input was started again within the period (below), so
the PC clock's error and the audio latency appear in DT. A period
whose first blocks are missing (monitoring started late) reaches the decode steps only if
enough blocks arrive before the next boundary. Blocks after the last decode step stay in the
buffer, but no automatic call uses them.

**The decode steps** (step = 3456 samples = 0.288 s):

| Mode | Step | Samples | Seconds after period start | Call | `nzhsym` given |
|---|---|---|---|---|---|
| FT8 | 41 | 141696 | 11.808 | early | 41 |
| FT8 | 47 | 162432 | 13.536 | early | 47 |
| FT8 | 50 | 172800 | 14.4 | final | 50 |
| FT4 | 21 | 72576 | 6.048 | the only one | not used |

The early calls happen only for live audio. WAV files are decoded with the same three FT8
stages, one after the other, by `jt9` and by `jt9a` (`jt9.f90` lines 552–569, `jt9a.f90` lines
100–122).

Each call gets a copy of the period buffer and its sample count, the parameters of 3.2.1,
"new data" = 1, "decode again" = 0 and the `nzhsym` of the table. The depth is the same for
all three FT8 calls. (The window also passes `npts8` = step·6912/16, which the FT8 and FT4
decoders do not use.)

**Default and other settings.** The table is the default: the multithreaded FT8 decoder is off
and the FT8 start setting is 3, "Normal". The start setting has the values 0 "two stage",
1 "three stage", 2 "early", 3 "normal", 4 "late"; it changes the steps only together with the
multithreaded decoder (final at step 49, 50 with an early call at 46, 48, 49 or 50). The
multithreaded decoder (`lib/ft8var/`) is a separate decoder, which can also defer a final decode
while the decoder is busy; it is out of scope.

**A period with a transmission.** When the window raises PTT at the start of its transmit
time, it stops monitoring unless the setting "Full Duplex Mode" is on (off by default): the
audio input stream is stopped. From then on no audio reaches the period buffer, the waterfall
draws no row (it draws one only while monitoring) and the signal meter shows 0. A call in work
goes on: the decoders have no cancel flag (3.2.1), and stopping the input does not touch it.
When the transmission ends, the window monitors again: the period buffer is reset first (its
samples are set to 0, its sample count to 0, and input samples waiting for a full block are
discarded), and the stream is started again. The audio after that goes into the buffer from
sample 0, the waterfall draws rows again and the meter shows the level again. A transmission
ends at the end of the window's transmit time, which it checks every 100 ms: 1 s plus the frame
length after the period start, 13.64 s in FT8 and 6.04 s in FT4; or earlier, when it is stopped
(Halt Tx). So the sample count of that period grows only from the restart, and a decode step is
reached only when its samples arrive after the restart and before the next boundary: after a
transmission to its end no call is made in that period; a restart no later than 3.192 s after
the period start reaches FT8 step 41, no later than 1.464 s step 47, no later than 0.6 s step
50, and no later than 1.452 s FT4 step 21. Such a call gets audio whose sample 0 is the first
sample after the restart, not the period start. The next period begins at its boundary as in
step 3.

#### 3.2.3 A busy decoder, progress and restart

Source: `widgets/mainwindow.cpp` `MainWindow::decode` lines 5279–5294, `decoderRequestDeadlineMs`
lines 6517–6529, `decoderDiagnosticIdleMs` lines 6511–6515, `markDecoderProgress` and its callers
(lines 6537–6563, 7121–7178), `logDecoderProgress` lines 6582–6637, `recoverDecoderAtBoundary`
lines 6716–6730, `requestDecoderRestart` lines 6389–6413, `abortJt9Transaction` lines
6479–6503, `dataSink` lines 2668–2672, `guiUpdate` lines 8455–8466; `widgets/mainwindow.h`
lines 217–218; `lib/decode_completion.f90` lines 64–88; `lib/ft8_decode.f90` lines 315,
331–333, 385.

Only one decode runs at a time. The decoder is busy from the moment a request is published
until its completion is consumed (3.2.4).

**A call that finds the decoder busy.** If the decoder has shown no progress for the deadline,
it is restarted, and this request is skipped as well because the new decoder is not ready yet.
Otherwise the request is dropped and never repeated. A request is also dropped while the
decoder process is starting.

**Deadline**, measured as the time since the last progress:

| Decode | Deadline |
|---|---|
| automatic live FT8 decode (a decode has completed since the decoder started, live audio, "new data" = 1, "decode again" = 0) | 10000 ms |
| automatic live FT4 decode (same conditions) | 6000 ms |
| any other decode, after a decode has completed since the decoder started | max(60000 ms, 4 · period) = 60000 ms for FT8 and FT4 |
| any other decode, before the first completed decode | max(300000 ms, 4 · period) = 300000 ms |

**Progress.** The idle time starts again at 0 when a request starts, and at each of these events:

- the decoder writes a decode line, its start line, or any line that is not a framed record;
- the progress counter in shared memory changes. The window reads it once per second. The
  decoder advances it at its first report call of a request; after that it looks at every 32nd
  call and advances the counter when at least 1 s has passed since the last advance. The FT8 and
  FT4 decoders of this part report only at the end of a call (the FT8 decoder disables the reports
  of a8).

So during an FT8 or FT4 call the progress is the decode lines: a call that runs longer than the
deadline without writing a decode is restarted by the once-per-second check.

**Checks that restart a decoder without progress for the deadline:**

1. every decode request that finds the decoder busy;
2. once per second (the window's timer runs every 100 ms);
3. FT8 only: at step 40 (11.52 s), when the decoder is busy;
4. FT8 only: at the PC-clock seconds 7, 22, 37 and 52, when the decoder is busy — only for live
   audio with a receive frequency above 45 MHz, or with the multithreaded decoder and start
   setting 0 or 1. In the default setting below 45 MHz this check does not run.

The window also lets the operator clear a hung decoder by hand, which restarts it at once.

**What a restart does.** Decode lines already waiting in the decoder's output are read and
shown first. Then the open request is aborted: its later output and its completion are
ignored and its decode count is set to 0. The decoder process is stopped and a new one is
started. Everything the old process held is lost: the decodes of the period so far (the FT8
early decodes and their subtraction), the a7 table (3.5.10) and the known hashed calls of
part 1. Until the new process completes a decode, the long deadline applies.

**The FT8 decoder's own time limits** (3.5.13) usually end stage 41 before 13.536 s and stage
47 before 14.4 s, so that the next call finds the decoder free. They are checked only between
candidates (stage 41) and between subtractions (stage 47), and stage 41 skips the check after a
candidate whose new decode is not stored because 200 messages are stored already.

#### 3.2.4 Results and the end of a period's decoding

Source: `lib/decoder_callbacks.f90` lines 627–633, 672; `widgets/mainwindow.cpp` line 1239,
`handleDecoderOutputEvent` lines 7182–7224, `readFromStdout` lines 7666–7682, `finishDecodeUi`
line 6792; `lib/jt9a.f90` lines 199–204; `DecodeOutputPlan.cpp`.

The decoder writes each decode as one line as soon as it is accepted, and flushes it. The window
reads the decoder's output whenever data arrives and shows each line at once. So the decodes of
stage 41 appear at about 11.8 s, before the period ends; those of the final stage after 14.4 s.
The window then applies its own display filters (for example a duplicate filter above 45 MHz);
they are not part of decoding.

A call is done when the decoder writes its completion (`<DecodeFinished>`) and the window
consumes it; then the decoder is free. For FT4 every call ends the period's decoding. For FT8
the period's decode count is set to 0 only after the call with `nzhsym` = 50, so the period's
decoding counts as done when the final call completes. If the final call is dropped because the
decoder is busy, the period has no final decode.

#### 3.2.5 What exists but is not described

Source: `CMake/Sources.cmake`; `lib/ft8/test_ft8q3.f90`.

The multithreaded FT8 decoder (`lib/ft8var/`, off by default) is a second, separate decoder. The
SuperFox decoder and the multi-signal Fox transmission are out of scope. `lib/ft8/ft8c.f90` is
not in the build; `lib/ft8/ft8q3.f90` is called only by a test program;
`lib/ft8/bpdecode174_91.f90` is built but no FT8 or FT4 routine calls it (the decoder of 3.4
contains its own BP). The a7 and a8 routines are used (3.5.10, 3.5.11).

### 3.3 Tools shared by the decoders

Source: `lib/nuttal_window.f90`; `lib/pctile.f90`; `lib/ft8/baseline.f90`;
`lib/ft4/ft4_baseline.f90`; `lib/polyfit.f90`; `normalizebmet` in `lib/ft8/ft8b.f90` lines
517–530; `lib/platanh.f90`; `lib/peakup.f90`.

**Nuttall window**, N points, i = 1 to N (counted from 1):

w(i) = 0.3635819 − 0.4891775·cos(2π(i−1)/N) + 0.1365995·cos(4π(i−1)/N) − 0.0106411·cos(6π(i−1)/N)

**Percentile** of n values at npct %: sort ascending; take the value at position
j = nint(n·npct/100), limited to 1..n (positions from 1).

**Baseline of a spectrum.** Input: a power spectrum s and a bin range ia..ib. Output: the noise
floor sbase.

1. Convert s(ia..ib) to dB: 10·log10(s).
2. Split ia..ib into 10 segments of nlen = (ib−ia+1)/10 bins (integer division), starting at
   ia.
3. In each segment, find the 10th percentile. Keep every bin of the segment whose dB value is
   not above it, as a point (x = i − i0, y = dB value), with i0 = (ib−ia+1)/2 (integer
   division). At most 1000 points are kept: when 1000 points are stored, each further point
   overwrites the 1000th.
4. Fit a polynomial of degree 4 (5 terms) to the points by least squares, all weights 1.
5. sbase(i) = polynomial(i − i0) + 0.65 dB, for i = ia..ib.

FT8 keeps sbase in dB and sets it to 0 outside ia..ib. FT4 converts it back to linear power,
10^(sbase/10). FT8: ia = max(1, nint(nfa/3.125)), ib = nint(nfb/3.125). FT4:
ia = max(nint(200/df), nfa), ib = min(1152, nfb), with nfa, nfb as bin numbers (3.6.2).

**Normalization of a bit metric:** for an array of n values compute the mean m and the mean
square q; if q − m² > 0 divide every value by √(q − m²), else divide by √q.

**Piecewise atanh**, used by BP. With z = |x| and the sign of x:

| z | y |
|---|---|
| z ≤ 0.664 | x/0.83 |
| 0.664 < z ≤ 0.9217 | sign·(z − 0.4064)/0.322 |
| 0.9217 < z ≤ 0.9951 | sign·(z − 0.8378)/0.0524 |
| 0.9951 < z ≤ 0.9998 | sign·(z − 0.9914)/0.0012 |
| z > 0.9998 | sign·7.0 |

**Parabolic peak:** for three values ym, y0, yp at −1, 0, +1,
dx = −(yp − ym)/(2·(yp + ym − 2·y0)); dx = 0 when the denominator is 0.

### 3.4 The decoder of the code

Source: `lib/ft8/decode174_91.f90`; `lib/ft8/osd174_91.f90`;
`lib/ft8/ldpc_174_91_c_parity.f90`.

FT8 and FT4 use the same decoder. Inputs: 174 LLRs, the number of OSD runs `maxosd`, the OSD
order `norder`, and `apmask` (1 marks a bit fixed by AP). Outputs: the 91 bits, the 174-bit
codeword, the number of hard errors (−1 = failure) and `dmin`.

#### 3.4.1 Belief propagation

The parity-check structure is WSJT-X's file `ldpc_174_91_c_parity.f90` (part 2): for each of
the 83 checks the list of its bits (at most 7), for each of the 174 bits its 3 checks.

1. Messages from bits to checks start as the channel LLRs. Messages from checks to bits start
   at 0. A running sum `zsum` starts at 0.
2. Repeat for iter = 0, 1, …, 30 (at most 31 rounds):
   1. For each bit: zn = llr + sum of its 3 incoming check messages; for a bit with
      `apmask` = 1, zn = llr (AP bits are never updated). Add zn to `zsum`. For
      iter = 1..`maxosd`, save `zsum` as `zsave(iter)`.
   2. Hard decision: bit = 1 where zn > 0, else 0. Count the checks with odd parity (`ncheck`).
   3. If `ncheck` = 0, test the checksum of 3.1.2. If it fits: success. Hard errors = number of
      bits where (2·bit − 1)·llr < 0, with the channel LLRs; `dmin` = sum of |llr| over the
      bits where the hard decision of llr (1 where llr ≥ 0) differs from the codeword. Return.
      If it does not fit, continue.
   4. Stop rule (iter > 0): if `ncheck` decreased from the last round, set a counter to 0,
      else add 1. Stop BP when the counter is ≥ 5, iter ≥ 10 and `ncheck` > 15.
   5. Bit to check: the message is zn of the bit minus the message this check sent to it.
   6. Check to bit: t = tanh(−m/2) for each bit-to-check message m; for each bit and each of its
      checks, T = product of t over the other bits of that check; the message is
      2·atanh(−T) with the piecewise atanh of 3.3.
3. If BP did not succeed, run OSD (3.4.2) once for each i = 1..`maxosd` (at most 3) on
   `zsave(i)`. `maxosd` < 0 means BP only. (`maxosd` = 0 would run OSD once on the channel LLRs;
   no caller uses it.) The first OSD result with hard errors > 0 is returned. **Its hard-error
   count is OSD's own:** the number of bits where the OSD codeword differs from the hard
   decisions of `zsave(i)` (1 where `zsave(i)` ≥ 0), not of the channel LLRs. Only `dmin` is
   recomputed with the channel LLRs as in step 2.3. This count feeds the FT8 limit of 36 hard
   errors and the quality.

#### 3.4.2 Ordered-statistics decoding

Inputs: the 174 values of `zsave(i)` (called r here), `apmask`, and the order (2 in FT8 and
FT4). All 91 information bits (77 message and 14 checksum bits) are treated as free bits of the
code; the checksum only tests the result.

1. Generator: row i (i = 1..91) is the codeword of the unit vector e_i (encoder of part 2,
   without the checksum).
2. Hard decisions h = 1 where r ≥ 0. Sort the 174 positions by |r|, largest first, and reorder
   the generator columns, h, r and `apmask` the same way. Below, "position" means the
   reordered position 1..174.
3. Gaussian elimination over GF(2), for id = 1..91: search the first 1 in row id among the
   columns id..111; swap that column (with its position) to id; clear column id in all other
   rows. If row id has no 1 in columns id..111, nothing is done for this id: column id is left
   as it is, without a unit vector.
4. Order 0: m0 = h at positions 1..91; c0 = m0 times the transformed generator. `dmin` = sum
   of |r| where c0 ≠ h; `nhardmin` = their number.
5. Test patterns, order 1 with the first pre-processing rule, `nt` = 40, `ntheta` = 10: for every
   position p from 91 down to 1, and every q from p down to 1, the pattern flips p, and also q
   when q < p. Skip a pattern that flips a position whose `apmask` is 1. Re-encode m0 with the
   flips. Count the positions 92..131 (the first 40 parity positions) where the result differs
   from h, and add 1 (pattern of weight 1) or 2 (weight 2). When that count is ≤ 10, compute the
   full distance (sum of |r| over all differing positions); keep the word when the distance is
   smaller than the best so far, with `nhardmin` = its number of differing positions.
6. Undo the reordering. If the checksum of the result does not fit, `nhardmin` becomes
   negative (failure).

AP bits survive OSD for two reasons: the test patterns never flip them (step 5), and their |r|
is large, so they sort into the first positions, whose hard decisions form m0. When an AP bit
does not sort into positions 1..91 (because other bits are larger), OSD may change it.

The orders other than 2 exist in the routine but are not used by FT8 or FT4.

### 3.5 FT8 in WSJT-X

Source: `lib/ft8/ft8_params.f90`.

| Name | Value | Meaning |
|---|---|---|
| `NSPS` | 1920 | samples per symbol at 12000 Hz |
| `NMAX` | 180000 | samples of a period |
| `NFFT1` | 3840 | FFT length of the candidate spectra |
| `NSTEP` | 480 | time step of the candidate spectra (¼ symbol, 0.04 s) |
| `NHSYM` | 372 | number of candidate spectra (180000/480 − 3) |
| `NDOWN` | 60 | decimation: 12000 Hz → 200 Hz, 32 samples per symbol |

#### 3.5.1 The three stages

Source: `lib/ft8_decode.f90` `decode` lines 163–340; `lib/ft8_engine_kernel.f90` line 173;
`lib/decoder_engine.f90` lines 1632–1638; earlier versions: `lib/ft8_decode.f90` at tags
`v2.7.0` and `v3.0.0`.

WSJT-X calls the FT8 decoder three times in a period (3.2.2):

| Stage | Samples available | Time after period start | What the stage does |
|---|---|---|---|
| 41 | 141696 | 11.808 s | full search and decoding, no AP; decodes are shown at once |
| 47 | 162432 | 13.536 s | no new decodes; subtracts the signals decoded at stage 41 |
| 50 | 172800 | 14.4 s | final: full search and decoding with AP, then a7, then a8 |

The samples after the stage are zero.

Steps:

1. At every call: if the stage is 41, set the a7 parity (3.5.10) and allow a8 again for this
   period. If the stage is 41 or the UTC differs from the last call, move the current a7 table
   to the previous one (3.5.10).
2. Depth 1: stages 41 and 47 end here, with no early decodes. At stage 50, `dd` = the audio.
3. Stage 41: copy the audio to `dd` and to a second buffer `dd1`; clear the list of messages of
   this period. Run the passes of 3.5.2. Each decode is shown and stored (79 tones, frequency,
   DT; at most 200 per period).
4. Stage 47, if stage 41 decoded something: copy the audio to `dd`. For each stored decode
   whose DT is below 0.396 s, subtract it (3.5.9), with DT refinement only at depth 3. A
   signal with DT < 0.396 s ends before 13.536 s (0.5 + 0.396 + 79·0.16 = 13.536), so it is
   fully subtracted. Save the result in `dd1`. If stage 41 decoded nothing, stage 47 only
   copies the audio to `dd` and `dd1`.
5. Stage 50, if there were early decodes: `dd` = `dd1` for samples 0..162431 and the new audio
   after them. Subtract the early decodes not yet subtracted (DT ≥ 0.396 s), with DT
   refinement. Run the passes of 3.5.2 on `dd`. A message already in the list of this period's
   messages is not shown again; a new input clears that list (below).
6. Stage 50 then tries a7 (3.5.10) and a8 (3.5.11) on the residual `dd`.

**Which audio stage 50 uses.** When stage 41 decoded nothing, stage 50 does not copy the audio
again: the final passes work on the audio of stage 47, whose samples from 162432 on are zero.
Released WSJT-X behaves the same: in v2.7.0 and v3.0.0 the audio is also loaded only at
stages ≤ 47 and, at stage 50, only in the branch for early decodes. When the stage-47 call was
dropped because the decoder was busy (3.2.3), stage 50 works on the audio of stage 41: with
early decodes, `dd1` still holds the stage-41 audio, so samples 141696 to 162431 are zero;
without early decodes, the whole audio of stage 41 is used. When the stage-41 call was
dropped, the a7 parity and the a8 permission keep the values of the previous period, and the
table move of step 1 happens at the first call of the period with that old parity. A new
period starts a new input (3.2.2), which clears what the paragraph below names; the a7 table
is kept.

**What a new input clears.** The decoder engine releases the FT8 decoder's input when a call
names another input than the call before (a new period, 3.2.2) or another mode
(`lib/decoder_engine.f90` lines 1632–1633, `engine_release_input` lines 1272–1290, which calls
`release_ft8_input` of `lib/ft8_engine_kernel.f90`, lines 115–124). The release sets the audio
`dd` and `dd1` to zero and clears the early decodes, their count, their saved tones,
frequencies and DTs, the subtraction flags and the list of the period's messages with their
SNRs (`lib/ft8_decode.f90` `release_ft8_input`, lines 106–119). It keeps the a7 tables (3.5.10)
and the hash tables of part 1; they are cleared only when the whole decoder is reset
(`engine_reset_session`, `lib/decoder_engine.f90` lines 1298–1311: `reset_ft8_kernel`, which
calls `reset_ft8_a7`, `lib/ft8_engine_kernel.f90` lines 76–113, and `reset_pack77_state`, which
resets the hash tables) and when the decoder process is restarted (3.2.3). An FT4 call (3.6)
does not change the FT8 decoder's a7 tables.

**Decode again** (stage 50 with "decode again" set): `dd` = the full audio, `nfa` = `nfqso` −
20 Hz, `nfb` = `nfqso` + 20 Hz, and the SNR uses the other formula of 3.5.8.

#### 3.5.2 Passes

Source: `lib/ft8_decode.f90` lines 255–338.

At stages 41 and 50 the decoder runs up to 3 passes over the residual audio:

| Pass | Candidate threshold `syncmin` | Metric power `imetric` | Runs when |
|---|---|---|---|
| 1 | 1.3 (Deep), 2.1 (Fast, Normal) | 1 | always |
| 2 | same | 2 | always |
| 3 | same | 2 | not at depth 1; only when the period has at least one decode so far (including stage 41) |

Each pass:

1. Search candidates in `dd` (3.5.3), at most 1000.
2. For each candidate in order: fine synchronization, metrics and decoding (3.5.4 to 3.5.8). A
   decode is subtracted from `dd` at once (3.5.9). The big FFT of the down-conversion is
   computed once per pass, at its first candidate, so a subtraction changes the candidates of
   the next pass, not the rest of this pass.
3. A decode whose 37-character text equals one in the list of this period's messages (3.5.1) is
   not shown.
   When 200 messages are stored, further new decodes are not shown.

#### 3.5.3 Candidate search

Source: `lib/ft8/sync8.f90`; `lib/ft8/get_spectrum_baseline.f90` lines 38–50.

Output: up to 1000 candidates (frequency of tone 0, DT, sync value) and the baseline `sbase`.

1. **Spectra.** For j = 1..372: take 1920 samples starting at sample (j−1)·480, multiply by
   1/300, append 1920 zeros, real FFT of 3840 points. s(i, j) = |X(i)|² for bins i = 1..1920
   (bin i is i·3.125 Hz). No window.
2. **Baseline** `sbase` (3.5.8). This step also limits the range: if `nfa` < 100 it becomes
   100 (and, when `nfb` − `nfa` was below 100 Hz, `nfb` = 100 + that width); if `nfb` > 4910 it
   becomes 4910 (and, when the width was below 100 Hz, `nfa` = 4910 − width). The limited
   values are used by the search and by the later passes of the same call.
3. Bins searched: ia = max(1, nint(`nfa`/3.125)) to ib = nint(`nfb`/3.125).
4. **Sync measure.** For each bin i and lag j = −62..+62 (steps of 0.04 s, so ±2.48 s): for
   n = 0..6 let m = j + 12 + 4n (spectrum number; 12 = 0.5 s / 0.04 s, truncated). With the
   Costas array `3,1,4,0,6,5,2` of part 2 as c(n):
   - ta += s(i + 2·c(n), m) and t0a += Σ_{q=0..6} s(i + 2q, m), only when 1 ≤ m ≤ 372;
   - tb, t0b the same at spectrum m + 144 (array B, 36 symbols later);
   - tc, t0c the same at m + 288 (array C), only when m + 288 ≤ 372.

   sync_abc = (ta+tb+tc) / ((t0a+t0b+t0c − (ta+tb+tc))/6);
   sync_bc = (tb+tc) / ((t0b+t0c − (tb+tc))/6);
   sync2d(i, j) = max(sync_abc, sync_bc).
5. **Peaks.** For each bin: red(i) = largest sync2d over lags −13..+13, at lag jpeak(i);
   red2(i) = largest over −62..+62, at jpeak2(i) (the first maximum on ties).
6. **Normalization.** iz = ib − ia + 1. Sort red(ia..ib) ascending; base = the value at
   position nint(0.40·iz); divide red by base. The same for red2 with its own base. If
   nint(0.40·iz) < 1 there are no candidates.
7. **List.** Walk the bins in order of decreasing red, at most 1000 bins. For bin n: if
   red(n) ≥ `syncmin`, add (n·3.125 Hz, (jpeak(n) − 0.5)·0.04 s, red(n)). If jpeak2(n) ≠
   jpeak(n) and red2(n) ≥ `syncmin`, add (n·3.125, (jpeak2(n) − 0.5)·0.04, red2(n)). Stop at
   1000 entries. The DT of a candidate is relative to the nominal start.
8. **Near-duplicates.** For each pair of entries (later i, earlier j): if their frequencies
   differ by less than 4 Hz and their DTs by less than 0.04 s, set the sync of the weaker to 0;
   when equal, the earlier one is set to 0. The DTs of step 7, their difference and the limit
   0.04 s are single precision, so for some lags the rounding makes two entries one step of 0.04 s
   apart count as nearer than 0.04 s. Worked out exactly, the list has another order and other
   candidates.
9. **Order.** First every entry within 10 Hz of `nfqso` with sync ≥ `syncmin`, in list order;
   then the other entries with sync ≥ `syncmin` in order of decreasing sync, until 1000
   candidates.

#### 3.5.4 Fine synchronization of one candidate

Source: `lib/ft8/ft8b.f90` lines 109–174; `lib/ft8/ft8_downsample.f90`; `lib/ft8/sync8d.f90`.

**Down-conversion** to 200 Hz at frequency f0:

1. When the pass starts a new big FFT: real FFT of the 180000 samples followed by 12000 zeros
   (192000 points, 0.0625 Hz per bin).
2. Take bins nint((f0 − 9.375)/0.0625) (at least 1) to nint((f0 + 53.125)/0.0625) (at most
   96000), that is tone 0 − 1.5 tone spacings to tone 0 + 8.5 tone spacings. Put them at
   positions 0, 1, … of an array of 3200 zeros; k = their number.
3. Taper: multiply position i by 0.5·(1 − cos(π·i/100)) for i = 0..100, and position k−1−i by
   the same factor for i = 0..100.
4. Rotate the array left by nint(f0/0.0625) − (first bin taken), so that the bin of f0 is at
   position 0.
5. Backward complex FFT of 3200 points; multiply by 1/√(192000·3200).

The result is 3200 complex samples at 200 Hz with tone 0 at 0 Hz; sample m is at time m/200 s
from the start of the period; a symbol is 32 samples.

**Sync power** at start i0, with an optional frequency tweak vector: for each Costas symbol
n = 0..6 and each array offset 0, 36·32, 72·32, take the 32 samples from i0 + 32n + offset if
they lie wholly in 0..2811. Correlate with the reference r(k) = exp(i·2π·c(n)·k/32), k = 0..31
(multiplied point by point by the tweak vector when one is given): z = Σ samples·conj(r).
sync = Σ |z|² over the 21 symbols.

**Steps** (candidate frequency f1, candidate DT):

1. Down-convert at f1.
2. i0 = nint((DT + 0.5)·200). Find the start ibest in i0−10..i0+10 with the largest sync.
3. Frequency: for δf = −2.5, −2.0, …, +2.5 Hz use the tweak vector exp(i·2π·δf·k/200),
   k = 0..31, and compute the sync at ibest; keep the best δf; f1 = f1 + δf. (The code also
   shifts the samples by −δf, but step 4 overwrites them; this has no effect.)
4. Down-convert again at the new f1 (the big FFT is reused).
5. Time again: the best start in ibest−4..ibest+4.
6. DT in the period: xdt = (ibest − 1)/200 s. The reported DT is xdt − 0.5.
7. Symbol spectra: for symbol k = 1..79 take 32 samples from ibest + 32·(k−1) (zeros if they
   are not wholly in 0..2811), forward FFT of 32 points. cs(t, k) = X(t)/1000 and
   s8(t, k) = |X(t)| for t = 0..7 (bin t is tone t).

In all searches the first maximum is kept on ties.

#### 3.5.5 Hard sync check and bit metrics

Source: `lib/ft8/ft8b.f90` lines 176–269.

1. **Hard sync:** nsync = number of the 21 Costas symbols (k = 1..7, 37..43, 73..79) whose
   largest s8 is at the expected tone. Reject the candidate when nsync ≤ 6 (`imetric` = 1),
   ≤ 7 (`imetric` = 2), or ≤ 8 when `ndepth` ≤ 2.
2. **Metrics over 1, 2 and 3 symbols.** For nsym = 1, 2, 3, for each half (data symbols 8..36
   → bits 1..87; 44..72 → bits 88..174), for k = 1, 1+nsym, 1+2·nsym, … up to 29: let ks = k+7
   (first half) or k+43 (second half). For each of the 8^nsym values v of 3·nsym bits (the first
   symbol's 3 bits are the most significant):
   s2(v) = |Σ_{q=0..nsym−1} cs(gray(v_q), ks+q)| — the coherent sum of the complex bins of the
   hypothesized tones, with gray = `0,1,3,2,5,6,4,7`. With `imetric` = 2, s2 is squared. For
   each bit position b = 0..3·nsym−1 (b = 0 is the most significant):
   bm = max{s2(v) : bit b of v is 1} − max{s2(v) : bit b is 0}. It is stored for codeword bit
   1 + 3·(k−1) + 87·(half−1) + b when that is ≤ 174. The last group of a half reaches into the
   next Costas array; its bits beyond 87 are overwritten by the second half, bits beyond 174
   are dropped.
3. Five metric sets of 174 values:

| Set | Content |
|---|---|
| a | nsym = 1 |
| b | nsym = 2 |
| c | nsym = 3 |
| d | nsym = 1, each value divided by the larger of its two maxima (0 when that is 0) |
| e | for each bit, the one of a, b, c with the largest absolute value (a first on ties) |

4. Normalize each set (3.3), then multiply by 2.83. These are the LLRs `llra` … `llre`.

#### 3.5.6 Decoding passes of one candidate

Source: `lib/ft8/ft8b.f90` lines 271–513.

The passes run in order. The first accepted decode ends the candidate, and so does a
rejection by the weak-signal test of 3.5.8: no later pass, the AP passes included, is tried
for that candidate.

| Pass | LLRs | AP |
|---|---|---|
| 1 | `llra` (1 symbol) | none |
| 2 | `llrb` (2 symbols) | none |
| 3 | `llrc` (3 symbols) | none |
| 4 | `llrd` (1 symbol, normalized per bit) | none |
| 5 | `llre` (largest of 1–3) | none |
| 6, 8, 10, 12 | `llra` | AP type of the table in 3.5.7, entry (pass−4)/2 (integer division) |
| 7, 9, 11, 13 | `llrc` | the same type as the pass before |

(The code comment says the second pass of each AP type uses the 2-symbol metric; the code uses
`llrc`, the 3-symbol metric.)

Number of passes: when AP is on or `ncontest` = 7, 5 + 2·(number of AP types for `nQSOProgress`)
with CQ-only off, and 7 with CQ-only on (both AP passes of type 1); otherwise 5; and always 5 at
stages before 50.

Decoder settings per pass: order 2; `maxosd` = 2, or −1 (BP only) at depth 1. So depth 2 and
depth 3 use the same BP+OSD.

#### 3.5.7 A-priori decoding in FT8

Source: `lib/ft8/ft8b.f90` lines 63–104, 308–438; `lib/ft8/ft8apset.f90`;
`lib/77bit/packjt77_schema.f90` line 131.

An AP pass fixes some codeword bits. "Bit k = 1" means llr(k) = +apmag and `apmask`(k) = 1;
"bit k = 0" means llr(k) = −apmag and `apmask`(k) = 1. apmag = 1.1 · max|llr| of the pass's
LLR set. BP does not update fixed bits; for OSD see 3.4.2. Bits 1–77 are the message bits of
part 1; in a type 1 message (i3 = 1) they are c28 (1–28), r1 (29), c28 (30–57), r1 (58),
R1 (59), g15 (60–74), i3 (75–77).

**The known bits.** `apsym` = the first 58 bits of the packed message "MyCall DxCall RRR"
(written "<MyCall> DxCall RRR" when MyCall is not a standard call). Their validity depends on
`ncontest`:

| `ncontest` | `apsym` is valid when |
|---|---|
| 0 to 5 | packing gives i3 = 1 and unpacking gives the same text |
| 7 (Hound) | packing gives i3 = 1 and unpacking succeeds (the text is not compared) |
| 6 (Fox) | always (Fox uses no AP) |

If MyCall has fewer than 3 characters or the test fails, all types ≥ 2 are skipped. If DxCall
has fewer than 3 characters, the dummy `KA1ABC` is packed and bits 30–58 are marked unknown:
types ≥ 3 are skipped. `aph10` = the 10-bit hash of DxCall (part 1), for Hound mode.

**AP types per step of the contact:**

| `nQSOProgress` | State (auto-sequencer) | AP types in order |
|---|---|---|
| 0 | CALLING CQ (Tx6) | 1, 2 |
| 1 | CALLING STN (Tx1) | 2, 3 |
| 2 | REPORT (Tx2) | 2, 3 |
| 3 | ROGER_REPORT (Tx3) | 3, 4, 5, 6 |
| 4 | ROGERS (Tx4) | 3, 4, 5, 6 |
| 5 | SIGNOFF (Tx5) | 3, 1, 2 |

**`ncontest` values:** 0 none, 1 NA VHF, 2 EU VHF, 3 ARRL Field Day, 4 ARRL RTTY Roundup,
5 WW Digi, 6 Fox, 7 Hound. (The code also handles 8, ARRL Digi, but the value is taken from 3
bits and cannot be 8.)

**Bits fixed by each type.** The "CQ word of the mode" is c28 = 2 (plain CQ) for `ncontest` 0
and 7, and the c28 value of "CQ TEST" (398841) for 1 and 2, "CQ FD" (1169) for 3, "CQ RU"
(1510) for 4, "CQ WW" (1647) for 5. The tails of bits 59–77 are R1 = 0, g15 = 32402 (RRR),
32404 (73) or 32403 (RR73), i3 = 001.

| Type | Meaning | `ncontest` | Bits fixed |
|---|---|---|---|
| 1 | CQ ? ? | 0–5, 7 | 1–28 = CQ word of the mode, 29 = 0, 75–77 = 001 |
| 2 | MyCall ? ? | 0, 1, 5 | 1–29 = `apsym` 1–29, 75–77 = 001 |
| 2 | | 2 | 1–28 = MyCall, 72–74 = 010, 75–77 = 000 (this is i3.n3 = 0.2, which 3.1.3 rejects; the type cannot succeed) |
| 2 | | 3 | 1–28 = MyCall, 75–77 = 000 |
| 2 | | 4 | 2–29 = MyCall, 75–77 = 011 |
| 2 | ? RR73; MyCall <DxCall> ? | 7 | 29–56 = MyCall, 57–66 = `aph10`, 72–74 = 001, 75–77 = 000 |
| 3 | MyCall DxCall ? | 0, 1, 2, 5, 7 | 1–58 = `apsym`, 75–77 = 001 |
| 3 | | 3 | 1–28 = MyCall, 29–56 = DxCall (`apsym` 30–57), 75–77 = 000; bits 72–74 are frozen at their received values |
| 3 | | 4 | 2–29 = MyCall, 30–57 = DxCall, 75–77 = 011 |
| 4, 5, 6 | MyCall DxCall RRR / 73 / RR73 | 0–5; and 7 for type 6 | 1–58 = `apsym`, 59–77 = tail of RRR, 73 or RR73 |
| 4 | MyCall RR73; ? <DxCall> ? | 7 | 1–28 = MyCall, 57–66 = `aph10`, 72–74 = 001, 75–77 = 000 |

**When an AP pass is skipped:**

- `ncontest` ≤ 5, type ≥ 3, and the candidate frequency is more than `napwid` from both
  `nfqso` and `nftx`;
- `ncontest` = 6 (Fox): no AP at all;
- `ncontest` = 7 (Hound): no AP above 950 Hz; types ≥ 2 need `aph10`; type 5 is skipped;
- type ≥ 2 without valid MyCall bits; type ≥ 3 without valid DxCall bits.

Hounds (`ncontest` = 7) use AP even when AP is switched off.

**Worked example (bits).** WSJT-X's `ft8code` gives for `CQ K1ABC FN42` the 77 bits

```text
00000000000000000000000000100000010011011110111100011010100010100001100110001
```

Bits 1–28 are `0000000000000000000000000010` (c28 = 2), bit 29 is `0`, bits 75–77 are `001`:
exactly the bits that AP type 1 fixes. For `W9XYZ K1ABC RRR`, `K1ABC W9XYZ 73` and
`K1ABC W9XYZ RR73`, `ft8code` gives bits 59–77 `0111111010010010001`, `0111111010010100001`
and `0111111010010011001`: the tails of types 4, 5, 6.

#### 3.5.8 Acceptance and the values of a decode

Source: `lib/ft8/ft8b.f90` lines 457–502; `lib/ft8_decode.f90` lines 293–330;
`lib/ft8/get_spectrum_baseline.f90`.

After a pass yields a codeword, the tests of 3.1.3 are applied in this order: hard errors
0..36; not all-zero; i3, n3; unpacking and contest-only texts. A failed test sends the
candidate to its next pass. Then:

1. Tones: the 79 tones of the message (part 2).
2. Subtract the signal from `dd` (3.5.9), without DT refinement.
3. SNR. xsig = Σ_{k=1..79} s8(tone_k, k)²; xnoi = Σ_{k=1..79} s8((tone_k + 4) mod 7, k)².
   - Normal: arg = xsig / xbase / 3.0·10⁶ − 1; SNR = 10·log10(arg) − 27 when arg > 0.1,
     else 10·log10(0.001) − 27.
   - Decode again: arg = xsig/xnoi − 1; SNR = 10·log10(arg) − 27 when arg > 0.1, else
     10·log10(0.001) − 27.
4. **Weak-signal test:** when nsync ≤ 10 and SNR < −25 dB, the decode is rejected and the
   candidate is finished: no further pass is tried. The signal stays subtracted.
5. Otherwise the SNR is raised to −25 dB if it is lower. The reported SNR is nint(SNR).

**xbase** = 10^((sbase(nint(f1/3.125)) − 40)/10), with f1 the candidate frequency before the
δf of 3.5.4. sbase is computed in each candidate search on the residual audio:

1. Window: the Nuttall window of 3840 points, multiplied by (2·1920/300) / (sum of the
   window).
2. For frames j = 1, 2, … while the frame fits in 180000 samples: 3840 samples starting at
   (j−1)·1920 (92 frames), times the window, real FFT; add |X(i)|² for bins 1..1920 to a sum
   spectrum.
3. Baseline of the sum spectrum (3.3) over the limited range of 3.5.3 step 2.

**Other values:**

| Value | Computation |
|---|---|
| DT | (ibest − 1)/200 − 0.5 s |
| Frequency | candidate bin · 3.125 Hz + δf |
| Hard errors, dmin | from the decoder of 3.4 (for an OSD result, the hard errors are OSD's count, 3.4.1 step 3) |
| Quality | 1 − (hard errors + dmin)/60 |
| Sync | the candidate's normalized sync value red or red2 |
| AP type | the type of the accepted pass, 0 for passes 1–5 |

The code gives the constants 3.0·10⁶, 27 and 40 without a derivation.

**Worked example (SNR arithmetic).** If xsig/xbase = 6.0·10⁷, arg = 20 − 1 = 19 and
SNR = 10·log10(19) − 27 = 12.79 − 27 = −14.21, reported as −14.

#### 3.5.9 Subtraction of a decoded signal

Source: `lib/ft8/subtractft8.f90`; `lib/ft8/gen_ft8wave.f90`; `lib/peakup.f90`.

dt is the start in the period (reported DT + 0.5 s), f0 the frequency.

1. Reference cref: the complex form of the transmitted waveform of part 2 for these 79 tones at
   f0 (BT = 2.0, with the ramps of the first and last symbol, amplitude 1), 151680 samples
   (79·1920), frame positions p = 0..151679. The phase is added up in single precision and cut off
   to an entry of the table, as 2.7 says; the subtraction needs these numerics.
2. First sample s0 = int(dt·12000 + 1 + idt) − 1, with idt = 0 unless refined. dt, the product
   and the sums are single precision, added in that order; int then truncates toward zero. For
   many starts this is one sample before the exact one: dt = 0.525 s gives s0 = 6299, not 6300.
   dt itself is, in the subtraction right after the decode, (ibest − 1) times the single-precision
   1/200; in the subtractions of the early decodes at stages 47 and 50 (3.5.1) it is that value
   less 0.5 and plus 0.5 again. The test on 0.396 s at stage 47 takes that value less 0.5, in
   single precision too.
3. camp(p) = dd(s0 + p)·conj(cref(p)), and 0 where s0 + p is outside 0..179999.
4. Low-pass: with the window w(j) = cos²(π·j/4000), j = −2000..2000, normalized to sum 1, the
   filtered value is cfilt(p) = Σ_j w(j)·camp(p + 1 − j). The kernel sits one sample early:
   cfilt(p) is centred on camp(p + 1). WSJT-X computes this as a circular convolution with
   FFTs of 180000 points (camp is zero beyond the frame).
5. Edge correction: for q = 0..2000, multiply cfilt(q) and cfilt(151679 − q) by
   1/(1 − Σ_{m=q..2000} w(m)).
6. dd(s0 + p) −= 2·Re(cfilt(p)·cref(p)) for every p whose sample lies in 0..179999.

**DT refinement:** do steps 2–6 on a copy for idt = −90, +90 and 0 samples. For each, the
residual power is the sum of |X|² over bins int((f0 − 9.375)/df) to int((f0 + 53.125)/df),
df = 12000/180000, of the real FFT (180000 points) of the 151680 subtracted frame samples. dx =
parabolic peak (3.3) of the values at −90, 0, +90. If |dx| > 1, do not subtract. Otherwise
subtract with idt = nint(90·dx).

#### 3.5.10 a7 decoding

Source: `lib/ft8/ft8_a7.f90` `ft8_a7_save` lines 29–81, `ft8_a7d` lines 83–410;
`lib/ft8_decode.f90` lines 164–185, 328, 342–377; `lib/77bit/packjt77.f90` `split77` lines
1392–1448; `doc/user_guide/en/decoder_notes.adoc` line 43.

a7 uses the decodes of the previous period of the same parity (even or odd 15 s periods) to
test a list of 206 likely messages. WSJT-X's guide describes it as "(Call_1 or CQ) Call_2 ?".

**Words.** A message text is split into words at blanks. When the text has at least 3 words, the
first word is `CQ`, the second is a valid CQ modifier and the third a valid call (part 1), the
first two words are merged into one word `CQ_<modifier>`. "Word 1", "word 2" … below are the
words after this merge.

**Table.** Parity = (UTC hhmmss / 5, integer division) mod 2, set at stage 41. Every shown decode
(of stages 41 and 50, and of a7 and a8) is saved for its parity, at most 200, unless its text
contains `/` or `<`, or word 1 starts with `CQ_` (so `CQ DX K1ABC FN42` is never saved).
Saved: frequency, DT, and "word1 word2" — or "CQ word2 word3" when word 1 is `CQ` and word 2 has
at most 2 characters — plus the last word when it is a 4-character grid (letters A–R, A–R,
digits, digits). An a8 decode is saved with the frequency `nfqso`, not its own. When the
current table is moved to the previous one (3.5.1 step 1), the previous table of that parity is
replaced. When a new decode is within 3 Hz of a previous entry that contains a blank followed
by the new entry's word 2, that previous entry is marked "do not use" (the station was already
decoded).

**Run:** only at stage 50, with AP on, `ncontest` not 6 or 7, and at least one saved entry in
the previous table of the current parity. CQ-only AP does not change it: `lapcqonly` reaches
only the passes of 3.5.7 (`lib/ft8_decode.f90` line 301; the a7 run, lines 342–377, does not
read it). It works on the residual audio after the passes of
stage 50 and computes the big FFT anew at its first entry. For each previous entry, in table
order, that is not marked and contains no `<`: call_1 = word 1, call_2 = word 2, grid4 =
characters 1–4 of word 3, blank when they are `RR73` or contain `+` or `-`. xbase =
10^((sbase(max(1, nint(f/3.125))) − 40)/10), with f the saved frequency and sbase from the last
candidate search of stage 50.

Steps for one entry:

1. Down-conversion, fine synchronization (3.5.4, starting from the saved DT and frequency),
   symbol spectra and the metric sets a, b, c, d (3.5.5 with `imetric` = 1, no hard sync test).
2. Messages i = 1..206, built in this order:
   1. Base: "call_1 call_2". When call_1 is `CQ` and i ≠ 5, the base is "QU1RK call_2" (a
      dummy).
   2. Brackets (CQ counts as a standard call): if call_1 is not a standard call, messages 1 and
      6..206 become "<call_1> call_2" and messages 2..4 "call_1 <call_2>". Else, if call_2 is
      not a standard call, messages 1..4 and 6 become "<call_1> call_2" and messages 7..206
      "call_1 <call_2>".
   3. Ending: 2 adds " RRR", 3 " RR73", 4 " 73". Message 5 is "CQ call_2 grid4" when call_2 is
      standard (without grid when grid4 is `RR73`), else "CQ call_2". Message 6 adds " grid4"
      only when call_2 is standard; otherwise it stays as built in step 2. Messages 7..206 add
      " ±NN" (i odd) or " R±NN" (i even), NN = −50 + (i−7)/2 (integer division), written with
      sign and 2 digits (`-50`, `+05`).
3. For each message: its codeword (part 2), the text packed with the truncating fallback (1.8.4);
   for each set a, b, c, d the distance = sum of |llr| over the bits where the hard decision
   differs from the codeword. dm = the smallest of the four.
   A message that cannot be packed even so, or whose 77 bits the unpacker rejects, stays among the
   206 with the all-zero codeword: its distance counts in dmin and dmin2. It is no message: when it
   is the best, the entry gives no decode. (WSJT-X would report `*** bad message ***` there if
   step 5 accepted it; two such messages have the same dm, so step 5 rejects them.)
4. Best = the message with the smallest dm (dmin); dmin2 = the second smallest.
5. Accept when dmin ≤ 100 and dmin2/(dmin + 10⁻⁶) ≥ 1.3; reject a `CQ` message with a standard
   call_2 and blank grid4, and a `QU1RK` message.
6. Reported: SNR = 10·log10(pbest/xbase/3.0·10⁶ − 1) − 27, at least −25 (−25 when the argument
   is not positive), with pbest = Σ s8(tone_k, k)² of the best message, converted to an integer
   by truncation toward zero; DT = (ibest − 1)/200 − 0.5; frequency = saved frequency + δf of
   step 1; AP type 7; quality 1.0; sync = the value of the last candidate of stage 50 (not
   recomputed). a7 decodes are not compared with the period's list of messages.

#### 3.5.11 a8 decoding

Source: `lib/ft8/ft8_a8d.f90`; `getmsg` in `lib/ft8/ft8_a7.f90` lines 412–492;
`lib/ft8_decode.f90` lines 371, 379–399; `lib/decoder_callbacks.f90` line 613; `lib/db.f90`;
`lib/smo121.f90`; `doc/user_guide/en/decoder_notes.adoc` line 44.

a8 is a list decoder at the receive frequency, "(MyCall or CQ) DxCall ?" in WSJT-X's guide. It
runs at stage 50, on the residual audio, when AP is on, `ncontest` is not 6 or 7, DxCall has at
least 3 and DxGrid at least 4 characters, no decode of this period lies within 3 Hz of `nfqso`,
and no a7 decode of this stage contains DxCall.

1. Down-convert at f1 = `nfqso` (3.5.4), with a new big FFT.
2. Messages: the list of a7 step 2 with call_1 = MyCall and call_2 = DxCall, except that
   message 5 is "CQ DxCall DxGrid(1:4)" (or "CQ DxCall" when DxCall is not standard), and the
   messages whose report lies outside −30..+30 are blank. A standard DxCall ending in `/R` or
   `/P` extends the list to 207 ("CQ DxCall"), and with a standard MyCall to 411: 208..211
   "<MyCall> DxCall" with nothing, RRR, RR73, 73; 212..411 "MyCall <DxCall>" with the reports of
   7..206, blank outside −30..+30. **A blank message, one that cannot be packed, even with
   the truncating fallback (1.8.4), and one whose 77 bits the unpacker rejects are tried too**,
   each with 79 times tone 0, a plain carrier. When such a message has the best peak there is no
   a8 decode.
3. For each message: complex waveform at 200 Hz, 32 samples per symbol, BT = 2, tone 0 at
   0 Hz, 2528 samples (points 0..2527), in single precision and with the table, as 2.7 says.
   For lag = −200..200 step 4, then lagpk−8..lagpk+8 step 1:
   for each point i, take the down-converted sample j = i + lag + 100 when 0 ≤ j ≤ 2527 (else 0),
   multiply by the conjugate waveform point, FFT of 3200 points, power times 10⁻⁶, smooth with
   weights ¼, ½, ¼ (the end bins unchanged). Keep the largest bin over all lags: its frequency
   f1 + bin·(200/3200) and its lag.
4. Best message = largest peak. Fail when the best frequency differs from f1 by more than 5 Hz.
5. SNR: normalize the best spectrum s1 by the mean of bins −200..−100 and 100..200, minus 1;
   sig = mean of the s1 values within ±32 bins that are ≥ half the largest of them;
   SNR = 10·log10(sig) − 35 (−99 when sig ≤ 1.259·10⁻¹⁰), at least −30. Reported as nint(SNR).
6. Probability: shift the samples by the frequency difference; for each symbol k take the 8 bin
   powers of a 32-point FFT starting at sample 32·(k−1) + nint((tbest + 0.5)/0.005), with
   tbest = lag/200; p = power of the expected tone / sum of the 8; plog = Σ ln p (ln 0.125 for a
   symbol whose 8 powers sum to 0). nhard = symbols whose strongest bin is not the expected tone.
   sigobig = (sum of expected-tone powers) / (sum of the strongest powers).
7. Reject when nhard > 54, plog < −159 or sigobig < 0.71. Reported: DT = tbest; frequency = the
   best frequency; AP type 8; sync 10.0; quality 0.16 when plog < −147 (so it gets the `?`
   mark), else 1.0.

#### 3.5.12 Decode depths

Source: `lib/ft8_decode.f90` lines 187–190, 223, 264–273; `lib/ft8/ft8b.f90` lines 190–192,
442–449.

| | 1 Fast | 2 Normal | 3 Deep |
|---|---|---|---|
| Stages 41 and 47 | only the a7 bookkeeping of 3.5.1 step 1 | run | run |
| Passes | 2 | 3 | 3 |
| Candidate threshold `syncmin` | 2.1 | 2.1 | 1.3 |
| Hard sync must exceed | 8 | 8 | 6 (pass 1), 7 (passes 2, 3) |
| Code decoder | BP only | BP + OSD (`maxosd` 2, order 2) | the same as 2 |
| DT refinement at stage 47 | – | no | yes |
| Subtraction | yes | yes | yes |
| AP (3.5.6) | when AP is on and `ncontest` is not 6, or when `ncontest` is 7 | the same as 1 | the same as 1 |
| a7, a8 | when AP is on and `ncontest` is neither 6 nor 7 | the same as 1 | the same as 1 |

(A code comment says depth 1 is "1 pass, bp"; the code runs 2 passes with subtraction.)

#### 3.5.13 Time limits and duplicates

Source: `lib/ft8_decode.f90` lines 224–237, 308–333, 405–420.

When decoding live audio (not a file), the FT8 decoder reads the PC clock as seconds within the
15 s period (values below 10 s count as +15 s):

- stage 41 stops after the current candidate when that time is ≥ 13.4 s; the check is skipped
  after a candidate whose new decode is not stored because 200 messages are stored already;
- stage 47 stops subtracting when it is ≥ 14.3 s (checked after each early decode).

Duplicates: a decode whose 37-character text equals one in the list of the period's messages
(any stage, any pass) is not shown. A new input clears that list (3.5.1): after a call of the
other mode between stage 41 and stage 47, stage 47 finds no early decodes and stage 50 shows
again a message stage 41 showed. a7 and a8 decodes are not compared with that list.

#### 3.5.14 Worked example

Source: WSJT-X `ft8sim "CQ K1ABC FN42" 1500.0 0.0 0 0 1 99` (no noise) and `ft8code` for the
same message.

A program that follows 3.5.3–3.5.5 gives:

1. First candidate: bin 480, 1500.0 Hz, lag jpeak = 1, DT = (1 − 0.5)·0.04 = 0.02 s, sync about
   47.
2. Fine synchronization: i0 = nint(0.52·200) = 104; best start ibest = 100; δf = 0.
3. xdt = (100 − 1)/200 = 0.495 s; DT = −0.005 s. (The signal starts at sample 6000 of
   12000 Hz, which is sample 100 at 200 Hz; the "− 1" of 3.5.4 step 6 gives −0.005.)
4. Hard sync: 21 of 21.
5. The signs of `llra` are the 174 codeword bits of `ft8code` (77 message bits, the checksum
   `00101100101110`, the 83 parity bits): 0 errors. The strongest bin of each symbol gives the 79
   tones `3140652000000001005476704606021533433140652736011047517007334745455133543140652` of
   `ft8code`.

### 3.6 FT4 in WSJT-X

Source: `lib/ft4/ft4_params.f90`.

| Name | Value | Meaning |
|---|---|---|
| `NSPS` | 576 | samples per symbol at 12000 Hz |
| `NMAX` | 72576 | samples decoded (21·3456, 6.048 s) |
| `NFFT1` | 2304 | FFT length of the candidate spectra (4 symbols) |
| `NSTEP` | 576 | time step of the candidate spectra (1 symbol) |
| `NHSYM` | 122 | number of candidate spectra ((72576 − 2304)/576) |
| `NDOWN` | 18 | decimation: 12000 Hz → 666.67 Hz, 32 samples per symbol |
| `NN` | 103 | symbols without the ramps |

#### 3.6.1 Input and passes

Source: `lib/ft4_decode.f90` `decode` lines 198–485.

FT4 is decoded once per 7.5 s period, when 72576 samples (6.048 s) have arrived (3.2.2). There
are no early stages. The decoder runs up to 3 passes over the residual audio:

| Depth | Passes | Subtraction | Code decoder | AP |
|---|---|---|---|---|
| 1 | 1 | no | BP only | no |
| 2 | up to 3 | yes | BP only | yes, except when `ncontest` ≥ 6 |
| 3 | up to 3 | yes | BP + OSD | yes, except when `ncontest` ≥ 6 |

Pass 2 runs only when pass 1 decoded something; pass 3 only when pass 2 decoded something new.
Each pass searches candidates (3.6.2) and tries each in order (3.6.3–3.6.6). The big FFT of the
down-conversion is computed once per pass, at the first candidate.

#### 3.6.2 Candidate search

Source: `lib/ft4/getcandidates4.f90`; `lib/ft4_decode.f90` lines 49, 210, 235–236.

The threshold `syncmin` is 1.18; at most 200 candidates.

1. For j = 1..122: 2304 samples starting at (j−1)·576, times 1/300, times the Nuttall window
   of 2304 points; real FFT; |X(i)|² for bins i = 1..1152 (df = 12000/2304 = 5.2083 Hz). savg =
   the mean over the 122 spectra.
2. Smooth: savsm(i) = mean of savg(i−7..i+7) for i = 8..1145; 0 elsewhere.
3. Range in bins: nfa = int(`nfa`/df), at least nint(200/df) = 38; nfb = int(`nfb`/df), at most
   nint(4910/df) = 943.
4. Baseline sbase of savg (3.3, FT4 variant). If any sbase(nfa..nfb) ≤ 0, there are no
   candidates. savsm(nfa..nfb) = savsm/sbase.
5. Peaks: for bins i = nfa+1..nfb−1 with savsm(i) ≥ both neighbours and ≥ `syncmin`:
   del = 0.5·(savsm(i−1) − savsm(i+1)) / (savsm(i−1) − 2·savsm(i) + savsm(i+1)) (0 when the
   denominator is 0); fpeak = (i + del)·df − 31.25 Hz (1.5 tone spacings: the peak of the
   average spectrum is in the middle of the 4 tones); skip if fpeak is outside 200..4910 Hz;
   speak = savsm(i) − 0.25·(savsm(i−1) − savsm(i+1))·del. Stop at 200 candidates.
6. Order: the candidates within 20 Hz of `nfqso` first, then the others; each group in order of
   increasing frequency.

So `nfa` and `nfb` bound the middle of the four tones: the peaks are searched in the bins
nfa+1 to nfb−1 and fpeak lies 31.25 Hz below the peak, so the lowest tone of a candidate lies
from 31.25 Hz below the bin of nfa, but not below 200 Hz, to 31.25 Hz below the bin of nfb
(`lib/ft4/getcandidates4.f90` lines 44–47, 51, 54, 60–61: the peak search and `fpeak`).

Each candidate is (f0 = fpeak, snr = speak − 1).

#### 3.6.3 Down-conversion and synchronization

Source: `lib/ft4/ft4_downsample.f90`; `lib/ft4/sync4d.f90`; `lib/ft8/twkfreq1.f90`;
`lib/ft4_decode.f90` lines 117–122, 238–310.

**Down-conversion** at frequency f0:

1. When the pass starts a new big FFT: real FFT of the 72576 samples (no padding),
   df = 12000/72576 = 0.16534 Hz.
2. An array of 4032 complex values (72576/18): position 0 = bin i0 = nint(f0/df); position i =
   bin i0+i and position 4032−i = bin i0−i, for i = 1..2016 (bins outside 0..36288 give 0).
3. Window, in bins relative to f0, with 63 bins = half a tone spacing, 504 bins = 4 tone
   spacings, 126 bins = one tone spacing: rising half-cosine 0.5·(1 + cos(π·(62−m)/63)) for
   m = 0..62 at offsets −126..−64; 1 from −63 to +440; falling 0.5·(1 + cos(π·m/63)) for
   m = 0..62 at offsets +441..+503; 0 elsewhere. The pass band is f0 − 1 to f0 + 4 tone
   spacings.
4. Multiply by the window and by 1/4032; backward complex FFT of 4032 points.

Result: 4032 samples at 666.67 Hz, tone 0 at 0 Hz, sample m at time m/666.67 s.

**Normalization:** after the first down-conversion, divide by √(Σ|c|²/4032).

**Sync power** at start i0 with frequency tweak idf (Hz). The four Costas arrays of part 2 are
`0,1,3,2`, `1,0,2,3`, `2,3,1,0`, `3,2,0,1`, starting at symbols 1, 34, 67, 100, that is at
samples i0, i0 + 33·32, i0 + 66·32, i0 + 99·32.

1. Reference of one array, points p = 0..63 (4 symbols × 16 points): the phase starts at 0 and
   grows by 2π·tone/16 per point, without reset between symbols. It is multiplied by the tweak
   tw(p) = exp(i·2π·idf·(p+1)/333.33).
2. Every second sample is used: z = Σ_{p=0..63} sample(start + 2p)·conj(ref(p)·tw(p)).
3. p(z) = |z|/64; sync = sum of p(z) of the four arrays; an array that is not used gives 0.
4. Arrays 2 and 3 are used only when all their samples lie in 0..4031.
5. Array 1 is used whole when it lies in 0..4031. When it starts before 0 (i0 < 0), let
   npts = (i0 + 127)/2, truncated toward zero. If npts ≤ 16 it gives 0. Otherwise
   z = Σ_{q=0..npts} sample(2q)·conj(ref(63 − npts + q)·tw(63 − npts + q)), that is npts + 1
   samples from sample 0 in steps of 2. When i0 is odd, each sample is paired with the reference
   point that belongs to the sample before it.
6. Array 4 is used whole when it lies in 0..4031. When it runs past 4031, let
   npts = (4032 − i4)/2, truncated, with i4 = i0 + 99·32. If npts ≤ 16 it gives 0. Otherwise
   z = Σ_{q=0..npts−1} sample(i4 + 2q)·conj(ref(q)·tw(q)).

**Search.** The start is searched in three segments, in this order:

| Segment | Start samples | DT range |
|---|---|---|
| 1 | 108..560 | −0.34 to +0.34 s |
| 2 | 560..1012 | +0.34 to +1.02 s |
| 3 | −344..108 | −1.02 to −0.34 s |

In each segment:

1. Coarse: idf = −12..+12 Hz step 3, start step 4 samples; keep the largest sync.
2. Fine: idf = best−4..best+4 step 1, start = best−5..best+5 step 1.
3. Skip the segment when the sync is below 1.2, and for segments 2 and 3 when it is below the
   sync of segment 1.
4. f1 = f0 + idf; skip if f1 ≤ 10 Hz or f1 ≥ 4990 Hz.
5. Down-convert again at f1; divide by √(Σ|c|²/3296) (sum over all 4032 samples).
6. Cut 3296 samples (103 symbols) cd(0..3295) from the best start ibest:
   - ibest ≥ 0: cd(n) = c(ibest + n) for ibest + n ≤ 4031, else 0;
   - ibest < 0: cd(n) = 0 for n < −ibest; cd(n) = c(n + ibest) for −ibest ≤ n ≤ 3295 + ibest;
     and cd(n) = 0 for the last −ibest samples (n > 3295 + ibest), although c holds data
     there. At ibest = −344 the last Costas array and the last data symbols are lost this way.
7. Metrics and decoding (3.6.4–3.6.6). If a pass yields a codeword, the candidate is finished;
   otherwise try the next segment.

#### 3.6.4 Symbol spectra and bit metrics

Source: `lib/ft4/get_ft4_bitmetrics.f90`; `lib/ft4_decode.f90` lines 315–336.

1. For k = 1..103: forward FFT of the 32 samples of symbol k; cs(t, k) = X(t), s4(t, k) = |X(t)|
   for t = 0..3 (tone spacing 20.833 Hz = one bin).
2. Hard sync: count the 16 Costas symbols whose largest s4 is the expected tone; reject when
   fewer than 8.
3. Metrics over 1, 2 and 4 symbols, over **all** 103 symbols: for nsym = 1, 2, 4 and
   ks = 1, 1+nsym, … while ks ≤ 104 − nsym: for each of the 4^nsym values v,
   s2(v) = |Σ_q cs(gray(v_q), ks+q)| with gray = `0,1,3,2`; for bit position b
   (b = 0 is the most significant): bm = max{s2 : bit 1} − max{s2 : bit 0}; stored at bit
   1 + 2·(ks−1) + b (bits 1..206).
4. Fill the ends: the 2-symbol set takes bits 205–206 from the 1-symbol set; the 4-symbol set
   takes bits 201–204 from the 2-symbol set and 205–206 from the 1-symbol set.
5. Normalize each of the three sets over all 206 bits (3.3).
6. Hard sync by bits: hard bit = 1 where the 1-symbol metric ≥ 0. Compare bits 1–8, 67–74,
   133–140, 199–206 with `00011011`, `01001110`, `11100100`, `10110001` (the Costas arrays
   through the Gray map). Reject when fewer than 20 of 32 agree.
7. LLRs: codeword bits 1–58, 59–116, 117–174 = metric bits 9–66, 75–132, 141–198, times 2.83.
   `llra` (1 symbol), `llrb` (2 symbols), `llrc` (4 symbols).

#### 3.6.5 Decoding passes and AP in FT4

Source: `lib/ft4_decode.f90` lines 132–197, 338–442; `doc/user_guide/en/decoder_notes.adoc`
lines 53–70.

| Pass | LLRs | AP |
|---|---|---|
| 1 | `llra` | none |
| 2 | `llrb` | none |
| 3 | `llrc` | none |
| 4, 5, 6 | `llrc` | AP type of the table below, entry pass−3 |

Number of passes: 3 + (number of AP types for `nQSOProgress`); 4 when CQ-only (one pass of
type 1); 3 at depth 1; 3 when `ncontest` ≥ 6. apmag = 1.1 · max|`llra`|.

Code decoder: order 2; `maxosd` = 2, or 3 when the candidate is within 50 Hz of `nfqso`; BP only
(−1) at depth 1 and 2. (The FT4 decoder sets a limit of 40 iterations but does not pass it; BP
uses its own 30.)

**AP types per step:**

| `nQSOProgress` | AP types |
|---|---|
| 0 | 1, 2 |
| 1 | 2, 3 |
| 2 | 2, 3 |
| 3 | 3, 6 |
| 4 | 3, 6 |
| 5 | 3, 1, 2 |

WSJT-X's guide gives types 3, 4, 5, 6 for steps 3 and 4 in both FT4 and FT8; the FT4 code tries
only 3 and 6.

**The known bits.** The message "MyCall DxCall RR73" is packed; it is valid when i3 = 1 and
unpacking gives the same text. Its 77 bits are XORed with `rvec` and encoded; `apbits` = the
174-bit codeword. Without DxCall (fewer than 3 characters) MyCall is used as dummy DxCall and bit
30 is marked unknown, so types ≥ 3 are skipped. All FT4 AP bits are in the scrambled domain
(after the XOR with `rvec`).

| Type | `ncontest` | Bits fixed |
|---|---|---|
| 1 | 0–5 | 1–29 = (CQ word of the mode, then 0) XOR `rvec` 1–29 |
| 2 | 0, 1, 5 | 1–29 = `apbits` 1–29 |
| 2 | 2, 3 | 1–28 = `apbits` 1–28 |
| 2 | 4 | 2–29 = MyCall c28 XOR `rvec` 2–29 |
| 3 | 0, 1, 2, 5 | 1–58 = `apbits` 1–58 |
| 3 | 3 | 1–28 = `apbits` 1–28; 29–56 = DxCall c28 (message bits 30–57) XOR `rvec` 29–56 |
| 3 | 4 | 2–29 = MyCall c28 XOR `rvec` 2–29; 30–57 = `apbits` 30–57 |
| 6 | 0–5 | 1–77 = `apbits` 1–77 |

Unlike FT8, FT4 does not fix the i3 bits in types 1, 2, 3. An AP pass is skipped when
`ncontest` ≤ 5, type ≥ 3 and the candidate is more than 50 Hz from `nfqso`; for type ≥ 2
without valid MyCall bits; for type ≥ 3 without valid DxCall bits.

**Worked example (bits).** WSJT-X's `ft4sim` gives for `CQ K1ABC FN42` the scrambled bits 1–29
`01001010010111101000100110010`. That is the CQ word (`0…010`, then `0`) XOR `rvec` 1–29
(`01001010010111101000100110110`): the bits that AP type 1 fixes.

#### 3.6.6 Acceptance and values

Source: `lib/ft4_decode.f90` lines 443–479.

After a pass yields a codeword:

1. Skip to the next pass when the 77 decoded bits are all zero.
2. XOR with `rvec`; unpack. If unpacking fails, the candidate is finished.
3. Tones: the 103 tones of the message (part 2).
4. Subtract (3.6.7), except at depth 1.
5. If the text equals a decode of this call, the candidate is finished without a new decode.
   (The list has room for 100 texts; the code does not check the limit.)
6. Report:

| Value | Computation |
|---|---|
| SNR | 10·log10(snr) − 14.8 with snr = speak − 1 of the candidate; −21 when snr ≤ 0; reported nint(max(−21, SNR)) |
| DT | ibest/666.67 − 0.5 s (ibest = first sample of the first Costas array) |
| Frequency | f1 = fpeak + idf |
| Quality | 1 − (hard errors + dmin)/60 |
| Sync | the sync power of the fine search |
| AP type | 0 for passes 1–3, else the pass's type |

The code gives the constant 14.8 without a derivation.

#### 3.6.7 Subtraction

Source: `lib/ft4/subtractft4.f90`; `lib/ft4/gen_ft4wave.f90`.

dt = ibest/666.67 s, with the literal 666.67 and not 12000/18; f0 the frequency.

1. Reference cref: the complex form of the transmitted waveform of part 2 for the 103 tones at
   f0, with the ramp-up and ramp-down symbols, 105·576 = 60480 samples, frame positions
   p = 0..60479. The phase is added up in single precision, as 2.7 says; the subtraction needs
   this.
2. First sample s0 = int(dt·12000 + 1 − 576) − 1 (the ramp-up symbol starts one symbol before
   the first Costas array). dt, the product and the sums are single precision, added in that
   order; int then truncates toward zero.
3. camp(p) = dd(s0 + p)·conj(cref(p)), and 0 where s0 + p is outside 0..72575.
4. Low-pass with w(j) = cos²(π·j/1400), j = −700..700, normalized to sum 1:
   cfilt(p) = Σ_j w(j)·camp(p + 1 − j), centred on camp(p + 1) like FT8's (circular
   convolution with FFTs of 72576 points). No edge correction.
5. dd(s0 + p) −= 2·Re(cfilt(p)·cref(p)) where the sample exists.

#### 3.6.8 Worked example

Source: WSJT-X `ft4sim "CQ K1ABC FN42" 1500.0 0.0 0 0 1 99` (no noise) and its printed bits.

A program that follows 3.6.2–3.6.4 gives: first candidate f0 ≈ 1500.52 Hz; segment 1, ibest =
333, idf = −1, so f1 ≈ 1499.52 Hz (shown as 1500); DT = 333/666.67 − 0.5 = −0.0005 s; hard sync
by bits 32 of 32; the signs of `llra` are the 174 bits of the codeword, 0 errors.

### 3.7 Comparing a decoder with WSJT-X

Source: `lib/jt9.f90` lines 45–133, 403–612; `lib/jt9_params_init.f90`;
`lib/streaming_apply.f90`; `lib/streaming_emit.f90` `streaming_emit_decode`; 3.1.4.

A decoder cannot be checked against fixed vectors bit for bit, because many choices (candidate
order, thresholds, subtraction) change which weak signals it finds. It is checked by decoding
the same audio as WSJT-X's program `jt9` and comparing the decodes.

**Calling `jt9` on a WAV file** (12000 Hz, 16-bit, mono): `jt9 -8 file.wav` for FT8,
`jt9 -5 file.wav` for FT4. Options: `-d` depth (default 1), `-L` and `-H` lowest and highest
frequency (default 200 and 4000 Hz), `-f` receive frequency (default 1500 Hz), `-c`, `-x`, `-g`
MyCall, DxCall, DxGrid (defaults `K1ABC`, `W9XYZ`, `EN37`; the value `b` makes a call blank; a `/`
ends the value, so a call with `/` stands in apostrophes inside the argument: `-c "'PJ4/K1ABC'"`),
`-Q` `nQSOProgress` (default 0), `-X` `nexp_decode` (default 0), of which the decoders take
the lowest three bits as `ncontest` (`lib/jt9.f90` lines 131, 256–258; `lib/decoder.f90` line
98), so `-X n` with n from 0 to 7 gives the activity n of 3.5.7; napwid is 75 Hz
(`lib/jt9_params_init.f90` line 123). `nftx` is set only on the streaming path, that of the
program `wsjt-codec --stream`: to the `rxfreq` frequency, unless `tx_audio_offset_hz` gives it
(`lib/streaming_apply.f90`); `jt9` refuses that path (`lib/jt9_stream_stub.f90`). On a WAV file
`jt9` does not set `nftx` (`lib/jt9.f90` lines 504–510 call `init_default_params` only). The UTC
is taken from the file name. For FT8, `jt9` runs the three stages 41, 47 and 50 of 3.5.1 one after
the other on the file (without the time limits); for FT4 it decodes the first 72576 samples. It
prints each decode in the format of 3.1.4 and has AP on for FT8 (FT4 uses AP at depth 2 and 3).
With several files in one run, the a7 table carries over from file to file.

**`wsjt-codec --stream`**, the same decoder, can be told with each period also what `jt9` cannot:
CQ-only AP (`ap_cq_only`), `nftx` (`tx_audio_offset_hz`), AP off in FT8 (`ft8_ap_on`) and napwid
(`ap_width_hz`); and, as `jt9` can, `nfqso` (`rxfreq`), `nQSOProgress` (`qso_progress_state`),
`ncontest` (`contest_type`), MyCall, DxCall and DxGrid (`mycall`, `his_call`, `his_grid`), `nfa`,
`nfb`, `depth` and `utc`. The line it gives for a decode has the message with its `?` (3.1.4), but
not the AP type.

| Value | Comparison between two decoders |
|---|---|
| Message text | exact; it fixes the 77 bits (part 1), except where a hashed call is shown as `<...>` |
| Set of decodes | each decode is matched with one of the other side; missing and extra decodes are differences to explain |
| Frequency | only approximately: it depends on the fine search; `jt9` prints the integer |
| SNR | only approximately; it depends on the estimator (3.5.8, 3.6.6) |
| DT | only approximately; `jt9` prints one decimal, and FT8's DT carries the −5 ms of 3.5.4 step 6 |
| AP mark | depends on the AP settings: with blank calls and `nQSOProgress` 0, FT8 can produce `a1`, and `a7` for a file when an earlier file of the same run has the same parity (UTC seconds 00/30 or 15/45) and gave decodes; a8 needs DxCall and DxGrid |

`jt9` does not print the 77 bits. A decoder without AP finds fewer decodes than `jt9` on weak
signals; such a difference is not a false decode.
