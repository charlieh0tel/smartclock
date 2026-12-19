# Enabling the 58503A's 10 MHz OUT B

The 58503A's main board has two spare outputs: a second 10 MHz, J15,
which takes three resistors fitted, and a second 1 PPS, J4, which
takes an FPGA design loaded ([`58503a-second-1pps.md`](58503a-second-1pps.md)).  This is the
first.

The 58503A's main board, 58503-60001 (Rev C on the bench unit), has
two 10 MHz output jacks.  J17, 10 MHz OUT A, is cabled to the rear
10 MHz BNC in the stock unit.  J15, 10 MHz OUT B, has its own output
stage on the board, but three resistors in that stage are not fitted,
so it is dead.  Fitting them makes OUT B a second 10 MHz output, level
with OUT A.  These are not the jacks the board marks OUT A and OUT B,
J4 and J5, which are pulse outputs (`bench.md`).
No parts list or service manual is known for this board; what follows
is from the bench unit.

## The two stages

Each output has its own stage.  On the component side, behind J17 are
Q12, Q13 (marked 2907A) and the 78M12 regulator U46; behind J15, Q8,
Q9 and the 78M12 U45.  All of them are fitted on both.

![The component side: J17 (10 MHz OUT A, cabled) and J15 (10 MHz OUT B), with their output stages](images/58503A-60001_RevC/58503a-j17-j15-front.jpg)

The 10 MHz comes from the oscillator's jack, J18, at the lower left in
this view of the other side, through a network of resistors and
capacitors, to the two stages at the bottom.

![The other side: the oscillator's jack at the lower left, a resistor and capacitor network above it, and the two output stages at the bottom](images/58503A-60001_RevC/58503a-ocxo-feed-back.jpg)

## What is missing

On the other side of the board the two stages are laid out alike, J17's
on the left and J15's on the right of the green strip under the CR21
label.  J15's lacks three parts that J17's has, all marked `56R2`,
56.2 Ω, in 0805 (about 2.3 by 1.23 mm):

- a pair side by side beside a capacitor, at the top of the stage, in
  parallel, 28.1 Ω; J17's are black;
- one at the end of the row of three `147R`, 147 Ω; J17's is blue.

The photo outlines J15's three empty footprints in yellow and J17's
three fitted parts in cyan.  They are the only empty footprints in
J15's stage in the photo, which is turned so that the CR21 label reads
upside down.

![Both stages from the other side, CR21 between them: J17's, on the left, has the black pair at the top and the blue 56R2 ending the row of three 147R, outlined in cyan; J15's, on the right, has empty footprints in their places, outlined in yellow](images/58503A-60001_RevC/58503a-j17-j15-back-closeup.jpg)

The black and blue parts differ in color, not size; possibly one is
thick film and the other thin film.  Why the board mixes them is not
known.  The two stages' black pairs share no node.

## Fitting them

Fit 56.2 Ω 0805 resistors in the three empty footprints on J15's side,
the ones outlined in yellow above.
The bench unit took Yageo RC0805JR-0756R, 56 Ω 5 % thick-film 0805s,
in place of the 1 % E96 value 56.2 Ω.  The two outputs then matched in
amplitude within 0.4 % (below), so the exact part is not needed.

## Checking

Terminate J15 and J17 each in 50 Ω and compare them on a scope,
through cables of equal length.  On the bench unit J17 was read at
the rear 10 MHz BNC, through its internal cable, on channel 1, and
J15 through a jumper of about that cable's length from its SMB, on
channel 3.  They read 625.00 mV and 622.78 mV rms on average, within
0.4 %, about +9 dBm each.  Over about 2,000 acquisitions J15 averaged
211 ps behind J17, standard deviation 362 ps, so about 8 ps standard
error: a fixed offset of about 0.2 ns, 0.8°, which includes whatever
the two paths' lengths differ by.  Through cables of unequal length
they had read 2.8 ns apart.

![Both outputs into 50 Ω, through matched cables, at 20 ns per division](images/58503A-60001_RevC/58503a-j17-j15-scope.png)

![The scope's statistics over about 2,000 acquisitions](images/58503A-60001_RevC/58503a-j17-j15-scope-stats.png)

Not yet measured: whether loading OUT B moves OUT A, the receiver's
reference output (`hardware-investigations.md`, item 18).

J15 has no panel connector: a cable from it to the rear panel is the
user's to add.
