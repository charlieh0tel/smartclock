# Command matrix

Generated from `crates/smartclock/commands.toml`.  Run `make docs`
to regenerate; a test fails if this file and the table disagree.

## What is in the table

| Tree | Commands | Hardware | Firmware | Manual |
| ---- | -------- | -------- | -------- | ------ |
| 58503A/B, 59551A | 163 | 103 | 8 | 52 |
| Z3801A, Z3816A | 139 | 66 | 72 | 1 |

**H** means the receiver answered it.  **F** means every keyword
appears in the firmware's own keyword table, so the spelling is
right, though no receiver has answered it yet.  **M** means
it was transcribed from a manual and nothing more.

| Class | Commands | Gate |
| ----- | -------- | ---- |
| Query | 108 | none |
| Control | 47 | `--allow-control` or `--allow-raw` |
| Dangerous | 8 | refused by the daemon; reachable only through `--allow-raw` passthrough or direct mode |

## Lists that bind

An entry's models are binding only for the models here, whose
lists have been audited against a receiver.  One of these is polled
only for the queries that name it; a typed read of any other
returns `NotListed` without anything reaching the receiver.  Any
other model is asked every query its tree has, except one naming
none but these and one whose `not_asked` names it.

The Z3817A is asked 36 of the `z3801` tree's 89 queries: idn, stb, position avg, sat tracking count, sat visible count, sync state, efc, led gpslock, ffom, tfom, tinterval, holdover unc pred, holdover unc now, holdover duration, holdover waiting, status screen, log count, log read, log wrap, oper condition, hardware condition, holdover condition, powerup condition, date, time, comm baud, comm parity, comm data bits, comm stop bits, efc absolute, oven tempco, reset log count, reset log read, reset log newest, reset log read all, reference status.

## Not asked

An entry's `not_asked` models are never asked it, whatever its
`models` say: their firmware's handler is a stub, their tree
lacks the path, or it answers what is not a reading.  This is
not an audit of the model.  The table cites the evidence beside each.

| Command | Tree | Not asked of |
| ------- | ---- | ------------ |
| `:DIAGnostic:LOG:WRAP?` | `hp58503` | 58503A |
| `:DIAGnostic:TEMPerature?` | `hp58503` | 58503B |
| `:DIAGnostic:LOG:WRAP?` | `z3801` | Z3801A, Z3816A |
| `:DIAGnostic:TEMPerature?` | `z3801` | Z3801A, Z3805A, Z3815A, Z3816A |
| `:DIAGnostic:IDENtification:GPSystem?` | `z3801` | Z3809A |

## Too long for one exchange

Marked `bulk`: the answer can run far past the status screen, the
longest reply one exchange's deadline is sized for.  `smartclock-cli
probe` skips these and the daemon refuses them:
`:DIAGnostic:LOG:READ:ALL?`, `:DIAGnostic:SLOG:READ:ALL?`.

## Undocumented

23 commands appear in none of the manuals here.  They were found
by building candidate paths from the firmware's keyword table and
sending them to a receiver: an unknown header returns -113 and
changes nothing, so a sweep is safe and settles the question.

| Command | Operation | Found on |
| ------- | --------- | -------- |
| `:DIAGnostic:PTIMe:TINTerval?` | tinterval reading | a 58503A |
| `:DIAGnostic:TEMPerature?` | temperature | a 58503A |
| `:DIAGnostic:ROSCillator:CURRent?` | oven current | a 58503A |
| `:DIAGnostic:ROSCillator:EFControl:ABSolute?` | efc absolute | a 58503A |
| `:DIAGnostic:ROSCillator:TCOefficient?` | oven tempco | a 58503A |
| `:DIAGnostic:IDENtification:GPSystem?` | gps engine identity | a 58503A |
| `:DIAGnostic:IDENtification:DEFault?` | model identity | a 58503A |
| `:DIAGnostic:GPSystem:TIME?` | gps engine time | a 58503A |
| `:DIAGnostic:GPSystem:UTC?` | gps engine utc | a 58503A |
| `:DIAGnostic:TOFFset?` | time offset | a 58503A |
| `:DIAGnostic:SLOG?` | reset log newest | a 58503A |
| `:DIAGnostic:ROSCillator:EFControl:DATA?` | efc data | a 58503A |
| `:DIAGnostic:GPSystem:ACURrent?` | gps acurrent | a 58503A |
| `:DIAGnostic:GPSystem:TRACking:LOG?` | tracking log | a 58503A |
| `:DIAGnostic:REFerence:GPSystem:QUEStionable:HYSTeresis?` | gps reference hysteresis | a 58503A |
| `:DIAGnostic:ROSCillator:EFControl:MODE?` | efc mode | a 58503A |
| `:DIAGnostic:TCODe:ERRor:AMASk?` | timecode error a mask | a 58503A |
| `:DIAGnostic:TCODe:ERRor:OMASk?` | timecode error o mask | a 58503A |
| `:DIAGnostic:TCODe:STATus:AMASk?` | timecode status a mask | a 58503A |
| `:DIAGnostic:TCODe:STATus:OMASk?` | timecode status o mask | a 58503A |
| `:DIAGnostic:TMODe:DATA?` | tmode data | a 58503A |
| `:DIAGnostic:TMODe:STATe?` | tmode state | a 58503A |
| `:PTIMe:UTC?` | ptime utc | a 58503A |

## Every command

One row per logical operation.  A blank cell means that tree has
no spelling for it, and the library returns `Unsupported` without
anything reaching the receiver.

| Operation | Class | 58503A/B, 59551A | Z3801A, Z3816A |
| --------- | ----- | ---------------- | -------------- |
| idn | Query | `*IDN?` H | `*IDN?` H |
| cls | Control | `*CLS` M | `*CLS` F |
| selftest | Control | `*TST?` M | `*TST?` F |
| ese set | Control | `*ESE` M | `*ESE` F |
| ese | Query | `*ESE?` H | `*ESE?` H |
| esr | Control | `*ESR?` H | `*ESR?` F |
| sre set | Control | `*SRE` M | `*SRE` F |
| sre | Query | `*SRE?` H | `*SRE?` H |
| stb | Query | `*STB?` H | `*STB?` H |
| position avg | Query | `:GPS:POSition?` H | `:PTIMe:GPSystem:POSition?` H |
| position actual | Query | `:GPS:POSition:ACTual?` H | `:PTIMe:GPSystem:POSition:ACTual?` H |
| position set | Control | `:GPS:POSition` M | `:PTIMe:GPSystem:POSition` F |
| position hold last | Query | `:GPS:POSition:HOLD:LAST?` H | `:PTIMe:GPSystem:POSition:HOLD:LAST?` H |
| position hold state | Query | `:GPS:POSition:HOLD:STATe?` H | `:PTIMe:GPSystem:POSition:HOLD:STATe?` H |
| survey progress | Query | `:GPS:POSition:SURVey:PROGress?` H | `:PTIMe:GPSystem:POSition:SURVey:PROGress?` F |
| survey state | Query | `:GPS:POSition:SURVey:STATe?` H | `:PTIMe:GPSystem:POSition:SURVey:STATe?` H |
| survey once | Control | `:GPS:POSition:SURVey:STATe ONCE` M | `:PTIMe:GPSystem:POSition:SURVey:STATe ONCE` F |
| survey powerup | Query | `:GPS:POSition:SURVey:STATe:POWerup?` H | `:PTIMe:GPSystem:POSition:SURVey:STATe:POWerup?` H |
| survey powerup set | Control | `:GPS:POSition:SURVey:STATe:POWerup` M | `:PTIMe:GPSystem:POSition:SURVey:STATe:POWerup` F |
| elevation mask | Query | `:GPS:SATellite:TRACking:EMANgle?` H | `:PTIMe:GPSystem:EMANgle?` H |
| elevation mask set | Control | `:GPS:SATellite:TRACking:EMANgle` M | `:PTIMe:GPSystem:EMANgle` F |
| sat ignore | Query | `:GPS:SATellite:TRACking:IGNore?` H | `:PTIMe:GPSystem:SATellite:TRACking:IGNore?` H |
| sat ignore set | Control | `:GPS:SATellite:TRACking:IGNore` M | `:PTIMe:GPSystem:SATellite:TRACking:IGNore` F |
| sat ignore count | Query | `:GPS:SATellite:TRACking:IGNore:COUNt?` H |  |
| sat include | Query | `:GPS:SATellite:TRACking:INCLude?` H | `:PTIMe:GPSystem:SATellite:TRACking:INCLude?` H |
| sat include set | Control | `:GPS:SATellite:TRACking:INCLude` M | `:PTIMe:GPSystem:SATellite:TRACking:INCLude` F |
| antenna delay | Query | `:GPS:REFerence:ADELay?` H | `:PTIMe:GPSystem:ADELay?` H |
| antenna delay set | Control | `:GPS:REFerence:ADELay` M | `:PTIMe:GPSystem:ADELay` F |
| time valid | Query | `:GPS:REFerence:VALid?` H |  |
| sat tracking | Query | `:GPS:SATellite:TRACking?` H | `:PTIMe:GPSystem:SATellite:TRACking?` H |
| sat tracking count | Query | `:GPS:SATellite:TRACking:COUNt?` H | `:PTIMe:GPSystem:SATellite:TRACking:COUNt?` H |
| sat visible | Query | `:GPS:SATellite:VISible:PREDicted?` H | `:PTIMe:GPSystem:SATellite:VISible:PREDicted?` H |
| sat visible count | Query | `:GPS:SATellite:VISible:PREDicted:COUNt?` H | `:PTIMe:GPSystem:SATellite:VISible:PREDicted:COUNt?` H |
| initial date set | Control | `:GPS:INITial:DATE` M | `:PTIMe:GPSystem:INITial:DATE` F |
| initial time set | Control | `:GPS:INITial:TIME` M | `:PTIMe:GPSystem:INITial:TIME` F |
| initial pos set | Control | `:GPS:INITial:POSition` M | `:PTIMe:GPSystem:INITial:POSition` F |
| sync state | Query | `:SYNChronization:STATe?` H | `:ROSCillator:STATe?` H |
| efc | Query | `:DIAGnostic:ROSCillator:EFControl:RELative?` H | `:DIAGnostic:ROSCillator:EFControl:RELative?` H |
| led gpslock | Query | `:LED:GPSLock?` H | `:LED:GPSLock?` H |
| led holdover | Query | `:LED:HOLDover?` H | `:LED:HOLDover?` H |
| ffom | Query | `:SYNChronization:FFOMerit?` H | `:PTIMe:FFOMerit?` H |
| tfom | Query | `:SYNChronization:TFOMerit?` H | `:PTIMe:TFOMerit?` H |
| tinterval | Query | `:SYNChronization:TINTerval?` H | `:PTIMe:TINTerval?` H |
| tinterval reading | Query | `:DIAGnostic:PTIMe:TINTerval?` H (58503A) | `:DIAGnostic:PTIMe:TINTerval?` H |
| holdover unc pred | Query | `:SYNChronization:HOLDover:TUNCertainty:PREDicted?` H | `:ROSCillator:HOLDover:TUNCertainty:PREDicted?` H |
| holdover unc now | Query | `:SYNChronization:HOLDover:TUNCertainty:PRESent?` H | `:ROSCillator:HOLDover:TUNCertainty:PRESent?` H |
| holdover duration | Query | `:SYNChronization:HOLDover:DURation?` H | `:ROSCillator:HOLDover:DURation?` H |
| holdover thresh | Query | `:SYNChronization:HOLDover:DURation:THReshold?` H | `:ROSCillator:HOLDover:DURation:THReshold?` H |
| holdover thresh set | Control | `:SYNChronization:HOLDover:DURation:THReshold` M | `:ROSCillator:HOLDover:DURation:THReshold` F |
| holdover exceeded | Query | `:SYNChronization:HOLDover:DURation:THReshold:EXCeeded?` H | `:ROSCillator:HOLDover:DURation:THReshold:EXCeeded?` H |
| holdover waiting | Query | `:SYNChronization:HOLDover:WAITing?` H | `:ROSCillator:HOLDover:WAITing?` H |
| holdover initiate | Control | `:SYNChronization:HOLDover:INITiate` M | `:ROSCillator:HOLDover:INITiate` F |
| holdover recover | Control | `:SYNChronization:HOLDover:RECovery:INITiate` M | `:ROSCillator:HOLDover:RECovery:INITiate` F |
| holdover limit ignore | Control | `:SYNChronization:HOLDover:RECovery:LIMit:IGNore` M | `:ROSCillator:HOLDover:RECovery:LIMit:IGNore` F |
| sync immediate | Control | `:SYNChronization:IMMediate` M | `:PTIMe:SYNChronization:IMMediate` F |
| status screen | Query | `:SYSTem:STATus?` H | `:SYSTem:STATus?` H |
| status screen lines | Query | `:SYSTem:STATus:LENGth?` H | `:SYSTem:STATus:LENGth?` H |
| error | Control | `:SYSTem:ERRor?` H | `:SYSTem:ERRor?` H |
| log read all | Query | `:DIAGnostic:LOG:READ:ALL?` H | `:DIAGnostic:LOG:READ:ALL?` H |
| log count | Query | `:DIAGnostic:LOG:COUNt?` H | `:DIAGnostic:LOG:COUNt?` H |
| log read | Query | `:DIAGnostic:LOG:READ?` H | `:DIAGnostic:LOG:READ?` H |
| log clear | Control | `:DIAGnostic:LOG:CLEar` M | `:DIAGnostic:LOG:CLEar` F |
| log wrap | Query | `:DIAGnostic:LOG:WRAP?` F (58503B) | `:DIAGnostic:LOG:WRAP?` F |
| led alarm | Query | `:LED:ALARm?` H | `:LED:ALARm?` H |
| status preset alarm | Control | `:STATus:PRESet:ALARm` M | `:STATus:PRESet:ALARm` F |
| oper condition | Query | `:STATus:OPERation:CONDition?` H | `:STATus:OPERation:CONDition?` H |
| oper event | Control | `:STATus:OPERation:EVENt?` H | `:STATus:OPERation:EVENt?` F |
| hardware condition | Query | `:STATus:OPERation:HARDware:CONDition?` H | `:STATus:OPERation:HARDware:CONDition?` H |
| hardware event | Control | `:STATus:OPERation:HARDware:EVENt?` H | `:STATus:OPERation:HARDware:EVENt?` F |
| holdover condition | Query | `:STATus:OPERation:HOLDover:CONDition?` H | `:STATus:OPERation:HOLDover:CONDition?` H |
| holdover event | Control | `:STATus:OPERation:HOLDover:EVENt?` H | `:STATus:OPERation:HOLDover:EVENt?` F |
| powerup condition | Query | `:STATus:OPERation:POWerup:CONDition?` H | `:STATus:OPERation:POWerup:CONDition?` H |
| quest condition | Query | `:STATus:QUEStionable:CONDition?` H | `:STATus:QUEStionable:CONDition?` H |
| quest event | Control | `:STATus:QUEStionable:EVENt?` H | `:STATus:QUEStionable:EVENt?` F |
| powerup event | Control | `:STATus:OPERation:POWerup:EVENt?` M | `:STATus:OPERation:POWerup:EVENt?` F |
| oper positive transition | Query | `:STATus:OPERation:PTRansition?` H | `:STATus:OPERation:PTRansition?` F |
| oper negative transition | Query | `:STATus:OPERation:NTRansition?` H | `:STATus:OPERation:NTRansition?` F |
| quest positive transition | Query | `:STATus:QUEStionable:PTRansition?` H | `:STATus:QUEStionable:PTRansition?` F |
| quest negative transition | Query | `:STATus:QUEStionable:NTRansition?` H | `:STATus:QUEStionable:NTRansition?` F |
| hardware positive transition | Query | `:STATus:OPERation:HARDware:PTRansition?` H | `:STATus:OPERation:HARDware:PTRansition?` F |
| hardware negative transition | Query | `:STATus:OPERation:HARDware:NTRansition?` H | `:STATus:OPERation:HARDware:NTRansition?` F |
| holdover positive transition | Query | `:STATus:OPERation:HOLDover:PTRansition?` H | `:STATus:OPERation:HOLDover:PTRansition?` F |
| holdover negative transition | Query | `:STATus:OPERation:HOLDover:NTRansition?` H | `:STATus:OPERation:HOLDover:NTRansition?` F |
| powerup positive transition | Query | `:STATus:OPERation:POWerup:PTRansition?` H | `:STATus:OPERation:POWerup:PTRansition?` F |
| powerup negative transition | Query | `:STATus:OPERation:POWerup:NTRansition?` H | `:STATus:OPERation:POWerup:NTRansition?` F |
| oper enable | Query | `:STATus:OPERation:ENABle?` M | `:STATus:OPERation:ENABle?` F |
| hardware enable | Query | `:STATus:OPERation:HARDware:ENABle?` M | `:STATus:OPERation:HARDware:ENABle?` F |
| holdover enable | Query | `:STATus:OPERation:HOLDover:ENABle?` M | `:STATus:OPERation:HOLDover:ENABle?` F |
| powerup enable | Query | `:STATus:OPERation:POWerup:ENABle?` M | `:STATus:OPERation:POWerup:ENABle?` F |
| quest enable | Query | `:STATus:QUEStionable:ENABle?` M | `:STATus:QUEStionable:ENABle?` F |
| oper positive transition set | Control | `:STATus:OPERation:PTRansition` M | `:STATus:OPERation:PTRansition` F |
| quest positive transition set | Control | `:STATus:QUEStionable:PTRansition` M | `:STATus:QUEStionable:PTRansition` F |
| hardware positive transition set | Control | `:STATus:OPERation:HARDware:PTRansition` M | `:STATus:OPERation:HARDware:PTRansition` F |
| holdover positive transition set | Control | `:STATus:OPERation:HOLDover:PTRansition` M | `:STATus:OPERation:HOLDover:PTRansition` F |
| powerup positive transition set | Control | `:STATus:OPERation:POWerup:PTRansition` M | `:STATus:OPERation:POWerup:PTRansition` F |
| oper negative transition set | Control | `:STATus:OPERation:NTRansition` M | `:STATus:OPERation:NTRansition` F |
| quest negative transition set | Control | `:STATus:QUEStionable:NTRansition` M | `:STATus:QUEStionable:NTRansition` F |
| hardware negative transition set | Control | `:STATus:OPERation:HARDware:NTRansition` M | `:STATus:OPERation:HARDware:NTRansition` F |
| holdover negative transition set | Control | `:STATus:OPERation:HOLDover:NTRansition` M | `:STATus:OPERation:HOLDover:NTRansition` F |
| powerup negative transition set | Control | `:STATus:OPERation:POWerup:NTRansition` M | `:STATus:OPERation:POWerup:NTRansition` F |
| oper enable set | Control | `:STATus:OPERation:ENABle` M | `:STATus:OPERation:ENABle` F |
| quest enable set | Control | `:STATus:QUEStionable:ENABle` M | `:STATus:QUEStionable:ENABle` F |
| hardware enable set | Control | `:STATus:OPERation:HARDware:ENABle` M | `:STATus:OPERation:HARDware:ENABle` F |
| holdover enable set | Control | `:STATus:OPERation:HOLDover:ENABle` M | `:STATus:OPERation:HOLDover:ENABle` F |
| powerup enable set | Control | `:STATus:OPERation:POWerup:ENABle` M | `:STATus:OPERation:POWerup:ENABle` F |
| lifetime count | Query | `:DIAGnostic:LIFetime:COUNt?` H | `:DIAGnostic:LIFetime:COUNt?` H |
| diag test | Control | `:DIAGnostic:TEST?` M |  |
| diag test result | Query | `:DIAGnostic:TEST:RESult?` H |  |
| query response | Query | `:DIAGnostic:QUERy:RESPonse?` H | `:DIAGnostic:QUERy:RESPonse?` H |
| timecode | Query | `:PTIMe:TCODe?` H | `:PTIMe:TCODe?` H |
| timecode format | Query | `:PTIMe:TCODe:FORMat?` H | `:PTIMe:TCODe:FORMat?` H |
| timecode format set | Control | `:PTIMe:TCODe:FORMat` F | `:PTIMe:TCODe:FORMat` F |
| date | Query | `:PTIMe:DATE?` H | `:PTIMe:DATE?` H |
| time | Query | `:PTIMe:TIME?` H | `:PTIMe:TIME?` H |
| time string | Query | `:PTIMe:TIME:STRing?` H | `:PTIMe:TIME:STRing?` H |
| tzone | Query | `:PTIMe:TZONe?` H | `:PTIMe:TZONe?` H |
| tzone set | Control | `:PTIMe:TZONe` M | `:PTIMe:TZONe` F |
| leap accumulated | Query | `:PTIMe:LEAPsecond:ACCumulated?` H | `:PTIMe:LEAPsecond:ACCumulated?` H |
| leap date | Query | `:PTIMe:LEAPsecond:DATE?` H | `:PTIMe:LEAPsecond:DATE?` H |
| leap duration | Query | `:PTIMe:LEAPsecond:DURation?` H | `:PTIMe:LEAPsecond:DURation?` H |
| leap state | Query | `:PTIMe:LEAPsecond:STATe?` H | `:PTIMe:LEAPsecond:STATe?` H |
| comm settings | Query | `:SYSTem:COMMunicate?` H |  |
| comm baud | Query | `:SYSTem:COMMunicate:SERial1:BAUD?` H | `:SYSTem:COMMunicate:SERial1:BAUD?` F |
| comm baud set | Dangerous | `:SYSTem:COMMunicate:SERial1:BAUD` M |  |
| comm parity | Query | `:SYSTem:COMMunicate:SERial1:PARity?` H | `:SYSTem:COMMunicate:SERial1:PARity?` F |
| comm parity set | Dangerous | `:SYSTem:COMMunicate:SERial1:PARity` M |  |
| comm data bits | Query | `:SYSTem:COMMunicate:SERial1:BITS?` F | `:SYSTem:COMMunicate:SERial1:BITS?` F |
| comm stop bits | Query | `:SYSTem:COMMunicate:SERial1:SBITs?` F | `:SYSTem:COMMunicate:SERial1:SBITs?` F |
| comm pace | Query | `:SYSTem:COMMunicate:SERial1:PACE?` H | `:SYSTem:COMMunicate:SERial1:PACE?` F |
| comm pace set | Dangerous | `:SYSTem:COMMunicate:SERial1:PACE` M |  |
| comm fduplex | Query | `:SYSTem:COMMunicate:SERial1:FDUPlex?` H | `:SYSTem:COMMunicate:SERial1:FDUPlex?` F |
| comm fduplex set | Dangerous | `:SYSTem:COMMunicate:SERial1:FDUPlex` M |  |
| comm preset | Dangerous | `:SYSTem:COMMunicate:SERial1:PRESet` M |  |
| system preset | Dangerous | `:SYSTem:PRESet` M | `:SYSTem:PRESet` F |
| language | Query | `:SYSTem:LANGuage?` H | `:SYSTem:LANGuage?` H |
| language set | Dangerous | `:SYSTem:LANGuage` M | `:SYSTem:LANGuage` F |
| flash erase | Dangerous | `:DIAGnostic:ERASe` M | `:DIAGnostic:ERASe` M |
| temperature | Query | `:DIAGnostic:TEMPerature?` H (58503A) | `:DIAGnostic:TEMPerature?` H |
| oven current | Query | `:DIAGnostic:ROSCillator:CURRent?` H (58503A) | `:DIAGnostic:ROSCillator:CURRent?` H |
| efc absolute | Query | `:DIAGnostic:ROSCillator:EFControl:ABSolute?` H (58503A) | `:DIAGnostic:ROSCillator:EFControl:ABSolute?` H |
| oven tempco | Query | `:DIAGnostic:ROSCillator:TCOefficient?` H (58503A) | `:DIAGnostic:ROSCillator:TCOefficient?` H |
| gps engine identity | Query | `:DIAGnostic:IDENtification:GPSystem?` H (58503A) | `:DIAGnostic:IDENtification:GPSystem?` H |
| model identity | Query | `:DIAGnostic:IDENtification:DEFault?` H (58503A) |  |
| gps engine time | Query | `:DIAGnostic:GPSystem:TIME?` H (58503A) |  |
| gps engine utc | Query | `:DIAGnostic:GPSystem:UTC?` H (58503A) |  |
| time offset | Query | `:DIAGnostic:TOFFset?` H (58503A) |  |
| reset log count | Query | `:DIAGnostic:SLOG:COUNt?` F | `:DIAGnostic:SLOG:COUNt?` H |
| reset log read | Query | `:DIAGnostic:SLOG:READ?` F | `:DIAGnostic:SLOG:READ?` F |
| reset log newest | Query | `:DIAGnostic:SLOG?` H | `:DIAGnostic:SLOG?` H |
| reset log read all | Query | `:DIAGnostic:SLOG:READ:ALL?` F | `:DIAGnostic:SLOG:READ:ALL?` H |
| reset log clear | Control | `:DIAGnostic:SLOG:CLEar` F | `:DIAGnostic:SLOG:CLEar` F |
| efc data | Query | `:DIAGnostic:ROSCillator:EFControl:DATA?` H (58503A) |  |
| gps acurrent | Query | `:DIAGnostic:GPSystem:ACURrent?` H (58503A) |  |
| tracking log | Query | `:DIAGnostic:GPSystem:TRACking:LOG?` H (58503A) |  |
| gps reference hysteresis | Query | `:DIAGnostic:REFerence:GPSystem:QUEStionable:HYSTeresis?` H (58503A) |  |
| efc mode | Query | `:DIAGnostic:ROSCillator:EFControl:MODE?` H (58503A) |  |
| timecode error a mask | Query | `:DIAGnostic:TCODe:ERRor:AMASk?` H (58503A) |  |
| timecode error o mask | Query | `:DIAGnostic:TCODe:ERRor:OMASk?` H (58503A) |  |
| timecode status a mask | Query | `:DIAGnostic:TCODe:STATus:AMASk?` H (58503A) |  |
| timecode status o mask | Query | `:DIAGnostic:TCODe:STATus:OMASk?` H (58503A) |  |
| tmode data | Query | `:DIAGnostic:TMODe:DATA?` H (58503A) |  |
| tmode state | Query | `:DIAGnostic:TMODe:STATe?` H (58503A) |  |
| ptime utc | Query | `:PTIMe:UTC?` H (58503A) |  |
| system pon | Dangerous |  | `:SYSTem:PON` F (Z3816A) |
| reference status | Query |  | `:DIAGnostic:REFerence:STATus?` H (Z3817A) |
