# Kenwood TM-D700 (A/E) serial command reference (consolidated)

Compiled 2026-12-09 from the sources listed at the end. **Nothing here has been tested on a radio.** Where sources disagree, the conflict is noted instead of resolved. The commands come from community reverse-engineering, not a Kenwood document. Kenwood's own manuals describe only the TNC and the COM port wiring.

## 1. Link settings

| Item | Value | Source |
|---|---|---|
| Connector | COM port, DB-9 male on the front of the main unit (not the removable panel) | Specialized Communications manual p.2 |
| Cable | Straight-through RS-232 (pin 1 to pin 1 ... pin 9 to pin 9), DB-9 female at each end | Kenwood manual, F6DQM |
| Serial format | 9600 baud, 8 data bits, no parity, 1 stop bit | Kenwood manual, F6DQM, Hamlib |
| Flow control | Hardware (RTS/CTS). Radio pin 7 RTS = RX enable, pin 8 CTS = TX enable | Kenwood manual, F6DQM; a Hamlib commit changed TM-D700/TM-D710 to hardware flow control |
| Baud setting | Menu 1-9-5 (COM PORT): 9600 / 19200 / 38400 / 57600; the manual says do not change the 9600 default when using the TNC | Kenwood manual, Hamlib (9600-57600) |
| Command terminator | Carriage return (CR, 0x0D); commands may be upper or lower case; fields are separated by commas; command and first field by a space | K7JAR, pytmd700, Hamlib (EOM_TH) |
| Replies | Echo of the command (with data for reads); `N` = recognised but a parameter is wrong or the item is empty; `?` = not recognised | F6DQM, K7JAR |
| Identify | `ID` returns `ID TM-D700` | F6DQM, K7JAR |

## 2. Commands to treat with care

| Command | Effect |
|---|---|
| `CIN` | overwrites the Call channel immediately |
| `CW` | overwrites a call channel |
| `DM` | writes DTMF memories |
| `MIN` | overwrites a memory immediately |
| `MNA` | writes memory names |
| `MW` | overwrites a memory channel |
| `PS` | power; see conflict note |
| `RC` | remote-control mode disables other functions |
| `REP` | repeater mode disables other functions |
| `SR` | master reset - erases settings and memories |
| `TT` | 1750 Hz tone, transmits immediately |
| `TX` | transmits immediately |
| `VW` | overwrites a VFO/programmable VFO |
| `SR 1` / `SR 3` | System/master reset (K7JAR warns "SR 1 = system master reset"; Hamlib's th.c contains both SR 1 and SR 3 strings). Never send casually. |

## 3. Commands for control without the front panel (the core set)

Per F6DQM unless noted. Reads and writes use the same format; the radio normally echoes a write back as confirmation.

| Command | Notes |
|---|---|
| `PS` / `PS 1` | Power. pytmd700 sends `PS 1` repeatedly to power the radio on. K7JAR says it can only turn off. **Conflict, test on your radio.** |
| `ID` | Identify; expect `ID TM-D700`. |
| `TC 1` | Starts the dialogue; reply `TS 1` (F6DQM). Purpose unclear (K7JAR "needs more evaluation"). |
| `AI 1` / `AI 0` | Radio sends (or stops sending) its new state when front-panel settings change. pytmd700 uses `AI 1` so it can follow the radio. |
| `TNC n` | 0 = TNC off, 1 = APRS, 2 = packet (K7JAR; N0RMO page "change TNC mode remotely"). |
| `BC x,y` | Band control and transmit band. `0,0` A is control and TX, `1,1` B is control and TX, `0,1` and `1,0` split (use with care). |
| `DL n` | Dual band: 0 = A or B only, 1 = both active. |
| `VMC b,n` | Mode of band b: 0 = VFO, 2 = memory, 3 = call. |
| `BUF b,ccc,fffffffffff,s,h,r,t,c,d,nn,dddd,cc,ooooooooo,a,l` | Get/set frequency and every parameter for band b (0 = A, 1 = B). Frequency in Hz, 11 digits. See section 4 for field values. |
| `FQ` | Returns the selected band frequency (11 digits) and step size. |
| `MC b,nnn` | Select memory channel nnn on band b (band must be in memory mode). |
| `MR 0,0,mem` / `MR b`  | Read memory contents / the active memory number on band b. |
| `MW 0,0,mem,...` | Write a memory channel (same fields as MR). `MW 0,0,mem` clears it. `MW 0,1,mem,freq,step` sets the split TX frequency. |
| `MNA 0,mem[,name]` | Read/write a memory name (8 characters). pytmd700 reads names with `MNA 0,001`. |
| `UP` / `DW` | Increment / decrement the memory channel or frequency by one step (immediate). |
| `ST n` | Frequency step size. |
| `PC b,x` | Output power of band b: 0 = high, 1 = medium, 2 = low. |
| `SQ b,nn` / `AG b,nn` | Squelch (00-1F) / volume (00-3F) for band b (A or B in K7JAR; 0/1 in pytmd700). N0RMO: volume changes are cancelled on a knob change and not saved. |
| `BY b` | Squelch state: 0 = closed, 1 = open (port/read-only). |
| `MD s` | 0 = FM, 1 = AM. |
| `TX` / `RX` | Transmit / receive. **TX transmits immediately.** |
| `MCNT s` | Mic control (menu 1-8-5) on/off. Mic buttons only work when on. |
| `APO n` | Auto power off (menu 1-9-3): 0 = off, 1 = 30 min, 2 = 60 min per K7JAR (the Kenwood manual says 3 hours). **Conflict.** |

## 4. Field values

- **Step (s):** 0 = 5 kHz, 1 = 6.25, 2 = 10, 3 = 12.5, 4 = 15, 5 = 20, 6 = 25, 7 = 30, 8 = 50, 9 = 100 kHz.
- **Shift/offset direction (h):** 0 = simplex, 1 = plus, 2 = minus (F6DQM also lists 3 = -7.1 MHz).
- **Offset (o):** Hz, 9 digits (e.g. 000600000 = 600 kHz).
- **Memory (ccc/mem):** 001-200; L0-L9 and U0-U9 for the programmable band-edge memories.
- **Tone number (nn) and CTCSS (cc):** 01 = 67.0 Hz, 02 = none, 03 = 71.9 Hz ... 39 = 250.3 Hz (F6DQM). pytmd700's program.py also notes "there is no tone 02".
- **DCS (dddd):** a 4-character index (xxx0, xxx = 001-104), the position in Kenwood's DCS list, not the code itself.

## 5. Full command table (K7JAR, with other sources noted)

Source key: **K** K7JAR table, **F** F6DQM protocol, **N** N0RMO/ON7LDS page, **H** Hamlib th.c (shared TH-D7/TM-D700 code, so the TM-D700 may not accept every one), **P** pytmd700. Tags: `soft` = emulates a key press, `port` = serial-only function, `n-n-n` = menu number.

| Cmd | Syntax | Description | Tag | Sources |
|---|---|---|---|---|
| `ABC` | `ABC s` | Get/Set Automatic Band Change; [OFF\|ON] | soft | K |
| `ABLG` | `ABLG str` | APRS Bulletin Group; str = [string], 0-29 characters | 3-O | K |
| `AD` | `AD s` | Get/Set Auto Display Dim; [OFF\|ON] | 1-1-4 | KN |
| `AG` | `AG b,n` | Get/Set Volume Setting; b = [A\|B], n = 0-3F = off to full cw | port | KHP |
| `AI` | `AI s` | Get/Set Output data to serial port; [OFF\|ON] | port | KFNHP |
| `AIP` | `AIP s` | Get/Set Advanced Intercept Point; [OFF\|ON] | 1-3-5 | KNH |
| `AMGG` | `AMGG str` | APRS MSG Group; str = [string], 0-59 characters | 3-P | K |
| `AMR` | `AMR s` | Get/Set APRS Auto Message reply; [OFF\|ON] | 3-M | KN |
| `AMSG` | `AMSG nn` | UNKNOWN; Recognized command but unknown input structure |  | K |
| `APO` | `APO n` | Get/Set Auto Power Off; n = 0:OFF, 1:30 MIN, 2:60 MIN | 1-9-3 | KH |
| `ARL` | `ARL nnnn` | Get/Set Position Limit; nnnn = 0000:OFF, nnnn:KM | 3-7 | KN |
| `ARLM` | `ARLM str` | Auto Reply Message; str = [string], 0-64 characters | 3-N | K |
| `ARO` | `ARO s` | Get/Set Auto Repeater Offset; [OFF\|ON] | 1-7-2 | KNH |
| `ASC` | `ASC b,s` | Get/Set Auto Simplex Check [A\|B], [OFF\|ON] | soft | K |
| `BC` | `BC x,y` | Get/Set Band TX and Control; 0,0:[A = TX & CT] 0,1:[B = TX A = CT] 1,0:[A = TX, B = CT] 1,1:[B = TX & CT] | soft | KFHP |
| `BCN` | `BCN s` | Get/Set Beacon mode; [OFF\|ON] | soft | K |
| `BEP` | `BEP s` | Get/Set Key Beep; [OFF\|ON] | 1-2-2 | KNH |
| `BEPT` | `BEPT n` | Get/Set Beep on APRS messages; 0:OFF, 1:MINE, 2:ALL NEW, 3:ALL | 3-F | KN |
| `BUF` | `BUF b,xyz` | Get/Set [A\|B] Frequency and Parameters xyz = ccc,fffffffffff,s,h,r,t,c,d,nn,dddd,cc,ooooooooo,a,l b = [0/1]---------- bank; 0:A, 1:B c = [001]---------- memory channel number; 001-200, L0-L9, U0-U9 f = [00146520000]-- frequency in Hz; 11 digits s = [0-9]---------- frequency tuning step; (see ST for values) h = [0]------------ offset direction; 0:none , 1:plus , 2:minus r = [0/1]---------- reverse; [OFF\|ON] t = [0/1]---------- tone; [OFF\|ON] c = [0/1]---------- ctcss; [OFF\|ON] d = [0/1] --------- dcs; [OFF\|ON] n = [00]----------- tone index; (see TN for values) d = [0000]--------- dcs index; (see DCSN for values) c = [00]----------- ctcss index; (see CTN for values) o = [000600000]---- offset frequency in Hz; 9 digits a = [0/1]---------- AM/FM; 0:FM, 1:AM l = [0/1]---------- lockout; [OFF\|ON] | port | KHP |
| `BVOL` | `BVOL n` | Get/Set Beep Volume; n = 0:off to 7:maximum | 1-2-1 | KN |
| `BY` | `BY b,s` | Get Squelch value; b = [A\|B], y = 0:closed, 1:open | port | KHP |
| `CH` | `CH s` | Get/Set Channel Display Mode, [OFF\|ON] | 1-4-2 | KN |
| `CIN` | `CIN ccc` | Copies current VFO values to Call Channel; ccc = channel number    Same as C-IN key - CAUTION: This is an IMMEDIATE command | soft | K |
| `CKEY` | `CKEY s` | Get/Set CALL key function; 0:CALL, 1:1750 Hz tone | 1-7-3 | KN |
| `CNT` | `CNT nncnt` | Get/Set LCD Contrast; nn = 00:light to 16:dark | 1-1-2 | KN |
| `CP` | `CP n` | Get/Set COM port bit rate; n = 0:9600, 1:19200, 2:38400, 3:57600 | 1-9-5 | KN |
| `CR` | `CR b,nCW xyzcr 0,0` | Get [A\|B] Call Channel Frequency and Parameters:Set [A\|B] Call Channel Frequency and Parameters: xyz = b,p,fffffffffff,s,h,r,t,c,d,nn,dddd,cc,ooooooooo,a where: p = 0 b = [0]------------ bank; [A\|B] p = [0]------------ main memory f = [00146520000]-- frequency in Hz; 11 digits s = [0-9]---------- frequency tuning step; (see ST for values) h = [0]------------ offset direction; 0:none , 1:plus , 2:minus r = [0/1]---------- reverse; [OFF\|ON] t = [0/1]---------- tone; [OFF\|ON] c = [0/1]---------- ctcss; [OFF\|ON] d = [0/1] --------- dcs; [OFF\|ON] n = [00]----------- tone index; (see TN for values) d = [0000]--------- dcs index; (see DCSN for values) c = [00]----------- ctcss index; (see CTN for values) o = [000600000]---- offset frequency in Hz; 9 digits a = [0/1]---------- AM/FM; 0:FM, 1:AM where: p = 1 b = [0]------------ bank; [A\|B] p = [1]------------ odd-split memory f = [00146520000]-- frequency in Hz; 11 digits s = [0-9]---------- frequency tuning step; (see ST for values) | port | KFH |
| `CT` | `CT s` | Get/Set CTCSS Enable; [OFF\|ON] | port | KH |
| `CTD` | `CTD b,y` | Get CTD Carrier Tone Detect; b = [A\|B], y = 0:none, 1:detected | port | K |
| `CTN` | `CTN nn` | Get/Set CTCSS Tone; nn = tone value index 01-39    See TN for values | soft | KH |
| `CW` | `CW (write form of CR)` | Write counterpart of CR (K7JAR lists the pair together; F6DQM documents the write format) | port | KFH |
| `DATE` | `DATE yymmdd` | Get/Set Date; yy = year, mm = month, dd = day | 1-6-4 | KN |
| `DATP` | `DATP n` | Get/Set Data Speed; n = 0:1200, 1:9600 | 1-9-6 | KN |
| `DCS` | `DCS s` | Get/Set DCS tone; [OFF\|ON] | soft | KH |
| `DCSN` | `DCSN nnnn` | Get/Set DCS code index; index = 0010 = DCS code 023 thru 1040 = DCS code 754 0010:023  0190:116  0370:225  0550:325  0730:452  0910:627 0020:025  0200:122  0380:226  0560:331  0740:454  0920:631 0030:026  0210:125  0390:243  0570:332  0750:455  0930:632 0040:031  0220:131  0400:244  0580:343  0760:462  0940:354 0050:032  0230:132  0410:245  0590:346  0770:464  0950:662 0060:036  0240:134  0420:246  0600:351  0780:465  0960:664 0070:043  0250:143  0430:251  0610:356  0790:466  0970:703 0080:047  0260:145  0440:252  0620:364  0800:503  0980:712 0090:051  0270:152  0450:255  0630:365  0810:506  0990:723 0100:053  0280:155  0460:261  0640:371  0820:516  1000:731 0110:054  0290:156  0470:263  0650:411  0830:523  1010:732 0120:065  0300:162  0480:265  0660:412  0840:526  1020:734 0130:071  0310:165  0490:266  0670:413  0850:532  1030:743 0140:072  0320:172  0500:271  0680:423  0860:546  1040:754 0150:073  0330:174  0510:274  0690:431  0870:565 0160:074  0340:205  0520:306  0700:432  0880:606 0170:114  0350:212  0530:311  0710:445  0890:612 0180:115  0360:223  0540:315  0720:446  0900:624 | port | KH |
| `DIG` | `DIG s` | Get/Set APRS digipeater; [OFF\|ON] | 3-K | KN |
| `DIM` | `DIM n` | Get/Set Backlight Control; n = 0:off, 1:bright to 4:dim | soft | KH |
| `DL` | `DL n` | Get/Set Dual Band; n = 0:A or B, 1:A and B are active | soft | KP |
| `DM` | `DM cc,n..ndm 00` | Get/Set DTMF Channel memory;    cc = channel number 00-09, n..n = up to 16 digits | 1-5-1 | KFN |
| `DMN` | `DMN cc,strdmn 00` | Get/Set DTMF Channel Name;    cc = channel number 00-09, str = [string] 0-8 characters | 1-5-1 | KN |
| `DS` | `DS s` | Get/Set DCD Sense; s = 0:DATA (RX) BAND, 1:A AND B BANDS | 1-6-2 | KN |
| `DTB` | `DTB b` | Get/Set Data Band; [A\|B] | 1-6-1 | KN |
| `DTBA` | `DTBA n` | Get/Set APRS data band; n = 0:A, 1:B, 2:A-TX B-RX, 3:A-RX B-TX | 3-I | KN |
| `DTM` | `DTM s` | Get/Set DTMF Monitor; [OFF\|ON] | 1-8-6 | KN |
| `DTX` | `DTX n` | Get/Set APRS Data TX mode; n = 0:MANUAL, 1:PTT, 2:AUTO | 3-C | KN |
| `DW` | `DW` | Deccrement memory channel or frequency step; IMMEDIATE command | soft | KFH |
| `FL` | `FL` | Get list of BAND limits; [FL] returns; 00118,00135,00136,00199,00136,00174,00200,00299,00300, 00399,00300,00399,00400,00523,00400,00469,00800,01299 | port | KF |
| `FQ` | `FQ` | Returns selected band frequency [00000000000], and step size 0-9 | port | KH |
| `FUNC` | `FUNC n` | Get/Set Multi-Function Mode Button; n = 1:MODE1, 2:MODE2, 3:MODE3 | 1-1-5 | KN |
| `GC` | `GC` | UNKNOWN; Recognized command but unknown input structure |  | K |
| `GM` | `GM` | UNKNOWN; Recognized command but unknown input structure |  | K |
| `GU` | `GU n` | Get/Set GPS Unit; n = 0:NOT USED, 1:NMEA, GPS 2:NMEA96 | 3-2 | K |
| `ICO` | `ICO x,y` | Get/Set APRS Icon; x = 0 then y = index to built in icons 0-15, x = 1 then y = index to APRS icon table | 3-8 | KN |
| `ID` | `ID` | Get Radio ID; returns 'TM-D700' | port | KFH |
| `KILO` | `KILO n` | Get/Set APRS unit of measure; n = 0:Mile, 1:km | 3-G | KN |
| `LAN` | `LAN` | UNKNOWN; Recognized command but unknown input structure |  | K |
| `LIST` | `LIST nnlist 01` | List message number [mn] returns; mn,cl,dt,tm,st,lt,ln,ic,ie,mt,dt,ms,cs mn = [nn]----------- message number; nn = 01-40 cl = [MYCALL-10]---- callsign dt = [mmdd]--------- date; mm = month, dd = day tm = [hhmm]--------- time; hh = hour, mm = minute st = [a]------------ station type; a = ascii character ?? lt = [ttttttx]------ latitude; x = 0:N, 1:S ln = [nnnnnnnx]----- longitude; x = 0:E, 1:W ic = [0]------------ icon; ie = [0]------------ icon ext; mt = [00]----------- message type; dt = [000000000000]- data; ms = [str]---------- message; cs = [000000000000]- course,speed,altitude??; | soft | K |
| `LK` | `LK n` | Get/Set Radio Keypad Lock; n = 0:no lock, 1:transceiver keys, 2:all functions accept receive | soft | KH |
| `MAC` | `MAC n` | Get/Set SSTV My Call Color; n = color 0:BLACK  2:RED      4:GREEN  6:YELLOW 1:BLUE   3:MAGENTA  5:CYAN   7:WHITE | 2-2 | K |
| `MC` | `MC b,nnn` | Get/Set Memory Channel on band [A\|B]; nnn = channel number | soft | KFHP |
| `MCL` | `MCL b,s` | Get/Set Memory Channel lockout; [A\|B], [OFF\|ON] | 1-4-3 | KN |
| `MCNT` | `MCNT s` | Get/Set Mic Control; [OFF\|ON] | 1-8-5 | KN |
| `MD` | `MD s` | Get/Set FM\|AM; s = 0:FM, 1:AM (decimal point elongates D700) | 1-3-4 | KNH |
| `MES` | `MES str` | Get/Set Power On Message; str = [string], 0-8 characters | 1-1-1 | K |
| `MHZ` | `MHZ` | Get MHZ Switch position; [OFF\|ON] | soft | K |
| `MIN` | `MIN ccc` | Copies current VFO values to Memory Channel; ccc = channel number    Same as M-IN key - CAUTION This is an IMMEDIATE command | soft | K |
| `MNA` | `MNA 0,n,strmna 0,001` | Get/Set Memory Name;    n = 001-200\|L0-L9\|U0-U9, str = [string] 0-8 characters | 1-4-4 | KFNHP |
| `MON` | `MON s` | Get/Set Monitor Mode; [OFF\|ON] Open/Close Squelch | soft | KH |
| `MP` | `MP n,xyzmp 1` | Get/Set My Position; n = 1-5, xyz = ddmmmmnnDDDMMMMee dd = degrees latitude;          DDD = degrees longitude; mm = minutes latitude;           MM = minutes longitude; mm = decimal minutes latitude;   MM = decimal minutes longitude; nn = north/south; 00:N, 01:S     ee = east/west; 00:E, 01:W | 3-4 | KN |
| `MPNA` | `MPNA n,strmpna 1` | Get/Set My Position Name; n = 1-5, str = [string], 0-8 characters | 3-4 | KN |
| `MR` | `MR xyzMW xyzmr 0,0,001` | Get [A\|B] Frequency and Parameters:Set [A\|B] Frequency and Parameters: xyz = r,p,ccc,fffffffffff,s,h,r,t,c,d,nn,dddd,cc,ooooooooo,a,l where: p = 0 r = [0]------------ required 0 p = [0]------------ main memory c = [001]---------- memory channel number; 001-200, L0-L9, U0-U9 f = [00146520000]-- frequency in Hz; 11 digits s = [0-9]---------- frequency tuning step; (see ST for values) h = [0]------------ offset direction; 0:none , 1:plus , 2:minus r = [0/1]---------- reverse; [OFF\|ON] t = [0/1]---------- tone; [OFF\|ON] c = [0/1]---------- ctcss; [OFF\|ON] d = [0/1] --------- dcs; [OFF\|ON] n = [00]----------- tone index; (see TN for values) d = [0000]--------- dcs index; (see DCSN for values) c = [00]----------- ctcss index; (see CTN for values) o = [000600000]---- offset frequency in Hz; 9 digits a = [0/1]---------- AM/FM; 0:FM, 1:AM l = [0/1]---------- lockout; [OFF\|ON] where: p = 1 r = [0]------------ required 0 p = [1]------------ odd-split memory c = [001]---------- memory channel number; 001-200, L0-L9, U0-U9 f = [00146520000]-- frequency in Hz; 11 digits s = [0-9]---------- frequency tuning step; (see ST for values) | port | KFH |
| `MSH` | `MSH` | Copy Memory to VFO; same as M>V key    CAUTION This is an IMMEDIATE command | soft | K |
| `MUTE` | `MUTE s` | Get/Set Mute; [OFF\|ON] | soft | KH |
| `MW` | `MW (write form of MR)` | Write counterpart of MR (K7JAR lists the pair together; F6DQM documents the write format) | port | KFHP |
| `MYA` | `MYA` | UNKNOWN; Recognized command but unknown input structure |  | K |
| `MYC` | `MYC str` | Get/Set APRS Callsign; str = [string], 0-9 characters | 3-1 | K |
| `NAR` | `NAR x,ynar 0` | Get/Set TX/RX deviation, x = [A\|B], y = [OFF\|ON] ??? | port | K |
| `NMSG` | `NMSG` | UNKNOWN; Recognized command but unknown input structure |  | K |
| `NP` | `NP s` | Get/Set LCD screen; s = 0:POSITIVE, 1:NEGATIVE | 1-1-3 | K |
| `OS` | `OS nnnn` | Get/Set Repeater Offset; nnnn = 9 full digits | 1-7-1 | KN |
| `PAMB` | `PAMB n` | Get/Set Position Ambiguity;    n = 0:OFF, 1:1 DIGIT, 2:2 DIGITS, 3:3 DIGITS, 4:4 DIGITS | 3-5 | KN |
| `PC` | `PC b,n` | Get/Set Power Control; [A\|B], n = 0:high, 1:medium, 2:low [PC 0] Gets Band A power setting [PC 1,2] Sets Band B power to low [L] | soft | KFH |
| `PF` | `PF x,yypf 1` | Mic Programmable Function Keys; x = key (1-4), yy = selection 00:Power    09:MR      18:A.B.C     27:Dim 01:A/B      10:CALL    19:M>V       28:Sub-Band  Sel 02:Monitor  11:MHz     20:M.In      29:DX 03:Enter    12:Tone    21:C.In      30:TNC 04:Voice    13:Rev     22:Lock      31:List 05:1750     14:Low     23:T.Sel     32:P.Mon 06:PM       15:Mute    24:Shift     33:BCon 07:Menu     16:Ctrl    25:Step      34:Msg 08:VFO      17:PM.In   26:Visual    35:Pos 1-8-11-8-21-8-31-8-4 |  | KN |
| `PIN` | `PIN n` | Copy current settings to PM Channel n; Same as P-IN key CAUTION This is an IMMEDIATE command | soft | K |
| `PKSA` | `PKSA s` | Get/Set APRS packet speed; s = 0:1200 bps, 1:9600 bps | 3-J | KN |
| `PM` | `PM n` | Get/Set Programmable Memory to n channel; n = 0:off, 1-5:channel | soft | K |
| `PMM` | `PMM n` | Get/Set Auto PM store; n = 0:ON, 1:OFF | 1-4-1 | KN |
| `POSC` | `POSC nn` | Get/Set Position Comment; nn = selection 00:Off Duty     05:Special     10:Custom 3 01:Enroute      06:Priority    11:Custom 4 02:In Service   07:Custom 0    12:Custom 5 03:Returning    08:Custom 1    13:Custom 6 04:Committed    09:Custom 2    14:Emergency ! | 3-6 | KN |
| `POSF` | `POSF` | UNKNOWN; Recognized command but unknown input structure |  | K |
| `PP` | `PP str` | Get/Set APRS Packet Path; str = [string], 0-79 characters | 3-B | K |
| `PS` | `PS` | Get/Set Power Switch; [OFF\|ON] (can only turn off) | soft | KP |
| `PT` | `PT n` | Get/Set DTMF Transmit pause; n = 0:100 ms, 1:200 ms, 2:500 ms,    3:750 ms, 4:1000 ms, 5:1500 ms, 6:2000 ms | 1-5-3 | KN |
| `PV` | `PV n,x,ypv 1` | Get/Set Progammable VFO; n = vfo band number, x = lower MHz frequency limit, y = upper MHz frequency limit Example Default Settings: [PV 1,00118,00135]    [PV 4,00200,00299]    [PV 7,00400,00523] [PV 2,00136,00199]    [PV 5,00300,00399]    [PV 8,00400,00469] [PV 3,00136,00174]    [PV 6,00300,00399]    [PV 9,00800,01299] | 1-3-1 | KFN |
| `RBN` | `RBN n` | VFO Subband selection  by active VFO A\|B; Band A active; 1:118, 2:144, 4:220, 6:300, 8:440 Band B active; 3:144, 5:300, 7:440, 9:1240 | soft | KF |
| `RC` | `RC s` | Get/Set Remote Control; [OFF\|ON] | 1-A-3 | KN |
| `RCA` | `RCA s` | Get/Set Remote Control Answer Back; [OFF\|ON] | 1-A-2 | KN |
| `RCC` | `RCC nnn` | Get/Set Remote Control Code; nnn = 000-999 | 1-A-1 | K |
| `REP` | `REP n` | Get/Set Repeater, n = 0:OFF; 1:LOCKED-BAND, 2:CROSS-BAND | 1-7-6 | KN |
| `REPH` | `REPH s` | Get/Set Repeater Hold; [OFF\|ON] | 1-7-5 | KN |
| `REV` | `REV s` | Get/Set REVERSE mode; [OFF\|ON] | soft | KH |
| `RSC` | `RSC n` | Get/Set SSTV RSV Text Color; n = color 0:BLACK  2:RED      4:GREEN  6:YELLOW 1:BLUE   3:MAGENTA  5:CYAN   7:WHITE | 2-6 | K |
| `RSV` | `RSV str` | Get/Set RSV message; str = [string], 0-10 characters | 2-5 | K |
| `RX` | `RX` | Set Receive Mode; This is an IMMEDIATE command | port | KFH |
| `SC` | `SC s` | Get/Set Scan Mode; [STOP\|START] | soft | KH |
| `SCC` | `SCC str` | Get/Set Sky Commander Callsign; str = [string], 0-9 characters | 4-1 | K |
| `SCR` | `SCR n` | Get/Set Scan Resume mode; n = 0:TIME, 1:CARRIER, 2:SEEK | 1-9-1 | KN |
| `SCT` | `SCT str` | Sky Command Transporter Callsign; str = [string], 0-9 characters | 4-2 | K |
| `SFT` | `SFT n` | Get/Set Repeater Shift; n = 0:None, 1:minus, 2:plus | soft | K |
| `SHT` | `SHT n` | Get/Set Squelch hang time; n = 0:OFF, 1:125 ms, 2:250 ms, 3:500 ms | 1-3-3 | KN |
| `SKTN` | `SKTN nn` | Get/Set Sky Command CTCSS Tone; nn = tone value index 01-39 See TN for values | 4-3 | K |
| `SM` | `SM b,nn` | Get Recieved signal strength on band [A\|B]; nn = 00-07 ??? | port | KH |
| `SMC` | `SMC n` | Get/Set SSTV Message Color; n = color 0:BLACK  2:RED      4:GREEN  6:YELLOW 1:BLUE   3:MAGENTA  5:CYAN   7:WHITE | 2-4 | K |
| `SMSG` | `SMSG str` | Get/Set SSTV Message; str = [string], 0-9 characters | 2-3 | K |
| `SMY` | `SMY str` | Get/Set SSTV Callsign; str = [string], 0-8 characters | 2-1 | K |
| `SPD` | `SPD` | UNKNOWN; Recognized command but unknown input structure |  | K |
| `SQ` | `SQ b,nn` | Get/Set Squelch; [A\|B], nn = 00:minimum to 1F:maximum | soft | KHP |
| `SR` | `SR 1` | *** WARNING THIS IS THE SYSTEM MASTER RESET *** | 1-9-7 | KH |
| `SSEL` | `SSEL n` | Get/Set Speaker Mode; n = 1:MODE1, 2:MODE2 | 1-2-3 | KN |
| `SSL` | `SSL b,nn` | Get S-meter squelch setting; [A\|B], nn = 00:minimum to 1F:maximum | port | K |
| `SSQ` | `SSQ b,s` | Get/Set S-Meter Squelch; [A\|B], [ON\|OFF] | 1-3-2 | KN |
| `ST` | `ST n` | Get/Set Frequency Step Size in kHz; n = 0:5, 1:6.25, 2:10, 3:12.5, 4:15, 5:20, 6:25, 7:30, 8:50, 9:100 | soft | K |
| `STAT` | `STAT n,strstat 1` | Get/Set APRS Status Text; n = 1-5, str = [string], 0-28 characters | 3-9 | KN |
| `STC` | `STC` | SSTV ? |  | K |
| `STM` | `STM` | SSTV ? |  | K |
| `STP` | `STP` | SSTV ? |  | K |
| `STR` | `STR` | SSTV ? |  | K |
| `STS` | `STS` | SSTV ? |  | K |
| `STT` | `STT` | SSTV ? |  | K |
| `STXR` | `STXR n` | Get/Set Status TX Rate, every nth packet; n = 0:OFF to 8:1/8 | 3-A | K |
| `TC` | `TC s` | Entering [TC 1] returns; TS 1, needs more evaluation |  | KFN |
| `TEMP` | `TEMP s` | APRS Temperature Units; 0 = F, 1 = C | 3-H | K |
| `TH` | `TH s` | TX Hold; [OFF\|ON] | 1-7-4 | KN |
| `TIME` | `TIME hhmm` | Get/Set Time; hh = hours, mm = minutes | 1-6-3 | KN |
| `TN` | `TN nn` | Get/Set PL Tone; nn = tone value index 01-39 01:67.0 09:91.5 17:118.8 25:156.7 33:210.7 02:71.9 10:94.8 18:123.0 26:162.2 34:218.1 03:74.4 11:97.4 19:127.3 27:167.9 35:225.7 04:77.0 12:100.0 20:131.8 28:173.8 36:233.6 05:79.7 13:103.5 21:136.5 29:179.9 37:241.8 06:82.5 14:107.2 22:141.3 30:186.2 38:250.3 07:85.4 15:110.9 23:146.2 31:192.8 08:88.5 16:114.8 24:151.4 32:203.5 | soft | KH |
| `TNC` | `TNC n` | Get/Set TNC; n = 0:off, 1:APRS, 2:Packet | soft | KN |
| `TO` | `TO s` | Get/Set PL Tone; [OFF\|ON] | soft | KH |
| `TOT` | `TOT n` | Get/Set PTT timeout, minutes; n = 0:3 min, 1:5 min, 2:10 min | 1-9-4 | KN |
| `TSP` | `TSP n` | Get/Set DTMF Transmission Speed; n = 0:SLOW, 1:FAST | 1-5-2 | KN |
| `TT` | `TT s` | Get/Set 1750 Mhz tone; [OFF\|ON] ??? WARNING IMMEDIATE TX |  | KH |
| `TX` | `TX s` | Set Transmit Mode, [A\|B] - WARNING IMMEDIATE TX | soft | KFH |
| `TXI` | `TXI n` | Get/Set APRS TX interval; n = 0:0.5 min, 1:1 min, 2:2 min, 3:3 min,    4:5 min, 5:10 min, 6:20 min, 7:30 min | 3-D | KN |
| `TYD` | `TYD` | UNKNOWN; [TYD] returns TYD 1,2,0F,1,,1 |  | KF |
| `TZ` | `TZ nn` | Get/Set Time Zone, 30 minute intervals; nn = 00-48 (-12 - +12) | 1-6-5 | K |
| `UDIG` | `UDIG nnn` | UIDIGI path | 3-L | K |
| `ULC` | `ULC x,yulc 0` | UNKNOWN; [ULC 0] returns ULC 0,1 - [ULC 1] returns ULC 1,1 |  | K |
| `UMC` | `UMC b,n` | Get/Set [A\|B] Operating mode; n = 0:VFO, 2:MR, 3:CALL | soft | K |
| `UMSG` | `UMSG n` | Get/Set Use Status Message [n], n = 1-5 | soft | KN |
| `UP` | `UP` | Increment memory channel or frequency step; IMMEDIATE mode command | soft | KFH |
| `UPOS` | `UPOS` | UNKNOWN; [UPOS] returns UPOS 1 |  | K |
| `UPR` | `UPR str` | Get/Set Unproto Message; str = [string], 0-9 characters Example: [UPR APK101] | 3-E | K |
| `VCS` | `VCS s` | Get/Set SSTV VC Shutter; [OFF\|ON] |  | K |
| `VMC` | `VMC b,n` | Get/Set Band Mode; [A\|B] n = 0:vfo, 2:memory, 3:call | soft | KFHP |
| `VO` | `VO` | UNKNOWN; Recognized command but unknown input structure |  | K |
| `VOM` | `VOM` | UNKNOWN; Voice Synthesizer? - [VOM] returns VOM 0 | 1-2-4 | K |
| `VR` | `VR nVW n,xyz` | Get [n] Programmable VFO Frequency and Parameters:Set [n,xyz] Programmable VFO Frequency and Parameters: xyz = n,fffffffffff,s,h,r,t,c,d,nn,dddd,cc,ooooooooo,a n = [0/1]---------- VFO bank number; n = 1-9 f = [00146520000]-- frequency in Hz; 11 digits s = [0-9]---------- frequency tuning step; (see ST for values) h = [0]------------ offset direction; 0:none , 1:plus , 2:minus r = [0/1]---------- reverse; [OFF\|ON] t = [0/1]---------- tone; [OFF\|ON] c = [0/1]---------- ctcss; [OFF\|ON] d = [0/1] --------- dcs; [OFF\|ON] n = [00]----------- tone index; (see TN for values) d = [0000]--------- dcs index; (see DCSN for values) c = [00]----------- ctcss index; (see CTN for values) o = [000600000]---- offset frequency in Hz; 9 digits a = [0/1]---------- AM/FM; 0:FM, 1:AM | port | KFH |
| `VS3` | `VS3` | Voice Synthesizer present? [VS3] returns VS3 0 |  | K |
| `VSC` | `VSC s` | Get/Set Visual Scan; [OFF\|ON] | soft | K |
| `VSL` | `VSL xxx,y` | Visual scan output; xxx = scan step count, y = signal stregnth | port | K |
| `VSM` | `VSM n` | Get/Set Visual Scan Mode, number of steps in scan; n = 1:Mode1 31 Ch, 2:Mode2 61 Ch, 3:Mode3 91 Ch, 4:Mode4 181 Ch | 1-9-2 | KN |
| `VVOL` | `VVOL n` | Get/Set Voice Synthesizer Volume; n = 0:min to 7:max? | 1-2-5 | K |
| `VW` | `VW (write form of VR)` | Write counterpart of VR (K7JAR lists the pair together; F6DQM documents the write format) | port | KFH |
| `WAY` | `WAY n` | Get/Set Waypoint Reporting format; n = 0:off, 1:6 DIGITS NEMA     3:8 DIGITS NEMA     5:6 DIGITS MAGELLAN 2:7 DIGITS NEMA     4:9 DIGITS NEMA     6:DGPS document.write(lastMod()); | 3-3 | KN |

## 6. Conflicts and unknowns

- **`PS`:** pytmd700 powers the radio on with `PS 1`; K7JAR says it can only turn off.
- **`APO`:** K7JAR describes 0/30/60 minutes; the Kenwood manual says 3 hours with the menu on/off.
- **Headless behaviour:** nothing documents what the radio does with the panel removed. G6ODT reports a drop back to standby after a short time and confused replies, while pytmd700's author reports daily use with mic control. Untested.
- **TNC versus control on one port:** the built-in TNC has a KISS mode that takes over the port (exit with binary `C0 FF C0`). How the radio switches between TNC and control modes (`TC`, `TNC`) is not documented.
- **Hamlib's th.c** is shared by several Kenwood HTs; use it for hints about command shapes, not as proof the D700 accepts a command.
- **Undocumented commands:** F6DQM and N0RMO both say many commands are unexplained. `TYD`, `GC`, `GM`, `LAN`, `SPD`, `UPOS`, `ULC` and others show as "recognised, structure unknown" in K7JAR.

## 7. Sources

- K7JAR, TM-D700A/E Serial Port Commands: https://www.qsl.net/k7jar/pages/D700Cmds.html (local: k7jar-serial-commands.html)
- F6DQM (Gabriel Rivat), TMD-700 Programming Protocol: https://www.radioamatore.info/attachments/058_TMD-700-Programming-Protocol.pdf (local: programming-protocol.pdf)
- N0RMO (Jim Gill) TM-D700A serial commands page, as mirrored by ON7LDS: ../tmd700-projects/web/on7lds-tmd700a.pdf
- Kenwood TM-D700A/E Instruction Manual and Specialized Communications manual (B62-1273-20): local PDFs in this folder
- pytmd700 (n1ywb): ../pytmd700 (monitor.py, control.py, program.py)
- Hamlib rigs/kenwood th.c, tmd700.c, tmd710.c: ../tmd700-projects/hamlib
- Related, different radios (same family, similar syntax): AG7GN/kenwood and LA3QMA/TM-V71_TM-D710-Kenwood in ../tmd700-projects
