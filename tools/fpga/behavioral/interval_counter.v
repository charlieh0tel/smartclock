// The FPGAs of HP's SmartClock receivers, behaviorally: the interval counter
// between the GPS 1 PPS and the receiver's own 1 PPS, the divider that makes
// that 1 PPS from 10 MHz, and the sequence that drives the interpolator's
// converter.  The tops, at the end, are z3805a_counter, the Z3805A's, and
// z3801a_counter, which the Z3801A and the 58503A share.  Each behaves at the
// pins as HP's design does, its oddities included, but for its delays:
// docs/firmware/fpga-toolchain.md ("The behavioral source") says how that is
// proved and what is not.  z3805a-trace.md and 58503a-z3801a-trace.md, there,
// describe HP's designs block by block.
//
// Everything runs on the 10 MHz clock but one flip-flop, the start's, which
// the GPS 1 PPS itself clocks.  HP's design has more clocks: its count is a
// ripple counter, the divider's tap clocks the stop, half the clock the test
// mode's start and stop, and two phases of a quarter of it the data bus's low
// bits.  All of those are made by flip-flops on the 10 MHz clock, so here each
// is an enable on that clock.  mapping.v has HP's flip-flop for each register.

`timescale 1ns / 1ps

module interval_counter #(
    // The 1 PPS's width: 1, the Z3805A's 31.4 us; 0, the 58503A's and the
    // Z3801A's 26.0 us.
    parameter LONG_PPS = 1
) (
    input clk,                  // P7, 10 MHz
    input reset_n,              // RESET: every flip-flop, to its value at configuration
    input gps_pps,              // P82

    // The CPU's port: an 8-bit bus and five address bits behind register 1.
    input select_n,             // P61
    input read,                 // P75, High to read, Low to write
    input [2:0] address,        // P66, P68, P69
    inout [7:0] data,           // P58, P59, P60, P62, P65, P67, P70, P71

    // The interpolator: a ramp charged for the start pulse's length, and the
    // converter that reads it.
    input [7:0] converter,      // P11 to P8, P6 to P3: the converter's byte
    output converter_select_n,  // P2
    output converter_write_n,   // P76
    output converter_read_n,    // P77
    output ramp_hold,           // P79, driven Low or not at all
    output start_pulse_n,       // P81
    output started,             // P72

    output pps,                 // P83 and P78, and the Z3805A's P45 and P14
    input pps_pad               // P83's pad, read back
);
    localparam [2:0] REGISTER_CONTROL = 3'd0;
    localparam [2:0] REGISTER_START = 3'd1;
    localparam [2:0] REGISTER_SYNC = 3'd3;

    localparam [23:0] COUNT_PRESET = 24'h555555;

    localparam [1:0] SYNC_RESTART = 2'd3;

    //------------------------------------------------------------------------
    // Register writes
    //------------------------------------------------------------------------

    // A write cycle is sampled, and one clock after it is first seen makes a
    // strobe one clock long; the address and the data are taken at the
    // strobe's end, so on the third clock edge of the cycle.
    reg [2:0] write_history = 3'd0;
    always @(posedge clk or negedge reset_n)
        if (!reset_n) write_history <= 3'd0;
        else write_history <= {write_history[1:0], !select_n && !read};
    wire write_strobe = write_history[2:1] == 2'b01;

    // Bit 2 of the bus has no input in HP's design, so no register has it.
    reg test_mode = 1'b1;           // HP's mode 3.
    reg preset = 1'b0;
    reg start_bit = 1'b0;
    reg reference = 1'b0;
    reg [4:0] read_address = 5'd0;
    reg [1:0] sync_kind = 2'd0;
    always @(posedge clk or negedge reset_n)
        if (!reset_n) begin
            test_mode <= 1'b1;
            preset <= 1'b0;
            start_bit <= 1'b0;
            reference <= 1'b0;
            read_address <= 5'd0;
            sync_kind <= 2'd0;
        end else if (write_strobe)
            case (address)
                REGISTER_CONTROL: begin
                    test_mode <= data[1:0] == 2'd3;
                    preset <= data[6];
                end
                REGISTER_START: begin
                    start_bit <= data[0];
                    reference <= data[1];
                    read_address <= data[7:3];
                end
                REGISTER_SYNC: sync_kind <= data[1:0];
                default: ;
            endcase

    // The preset clears most of the start and stop logic, directly, and the GPS
    // start a clock later.
    wire clear = preset || !reset_n;
    reg preset_delayed = 1'b0;
    always @(posedge clk or negedge reset_n)
        if (!reset_n) preset_delayed <= 1'b0;
        else preset_delayed <= preset;

    //------------------------------------------------------------------------
    // The start
    //------------------------------------------------------------------------

    // Outside the test mode the GPS 1 PPS makes the start, and clocks this
    // itself: the start pulse carries the fraction of a clock that the
    // interpolator measures.
    wire gps_start_clear = preset_delayed || !reset_n;
    reg gps_start = 1'b0;
    always @(posedge gps_pps or posedge gps_start_clear)
        if (gps_start_clear) gps_start <= 1'b0;
        else gps_start <= !test_mode;

    // In the test mode the clock makes a start, and a stop two clocks after it,
    // for the converter's reference measurements.
    reg test_phase = 1'b0;
    reg test_start = 1'b0;
    reg test_stop = 1'b0;
    always @(posedge clk or posedge clear)
        if (clear) begin
            test_phase <= 1'b0;
            test_start <= 1'b0;
            test_stop <= 1'b0;
        end else if (test_mode) begin
            test_phase <= !test_phase;
            if (!test_phase) begin
                test_start <= 1'b1;
                test_stop <= test_start;
            end
        end

    assign started = gps_start || test_start;

    wire start_pulse, ramp_free, gate_open, converter_write, converter_read;
    start_sequencer sequencer (
        .clk(clk), .clear(clear), .started(started), .start_bit(start_bit), .reference(reference),
        .start_pulse(start_pulse), .ramp_free(ramp_free), .gate_open(gate_open),
        .converter_write(converter_write), .converter_read(converter_read)
    );
    assign start_pulse_n = !start_pulse;
    assign ramp_hold = ramp_free ? 1'bz : 1'b0;
    assign converter_select_n = 1'b0;
    assign converter_write_n = !converter_write;
    assign converter_read_n = !converter_read;

    //------------------------------------------------------------------------
    // The stop, and the count
    //------------------------------------------------------------------------

    // The divider's tap stops the count, if it was started.  The count goes on
    // for the four clocks that the stop takes through `stopped_history`.
    wire tap_rises;
    reg tap_stop = 1'b0;
    always @(posedge clk or posedge clear)
        if (clear) tap_stop <= 1'b0;
        else if (tap_rises) tap_stop <= started;
    wire stopped = tap_stop || test_stop;

    reg [3:0] stopped_history = 4'd0;
    always @(posedge clk or negedge reset_n)
        if (!reset_n) stopped_history <= 4'd0;
        else stopped_history <= {stopped_history[2:0], stopped};

    reg [23:0] count = COUNT_PRESET;
    wire counting = gate_open && !stopped_history[3];
    always @(posedge clk or posedge clear)
        if (clear) count[23:1] <= COUNT_PRESET[23:1];
        else if (counting) count[23:1] <= count[23:1] + count[0];
    // Bit 0 alone takes the preset on the clock, so a clock later than the rest.
    always @(posedge clk or negedge reset_n)
        if (!reset_n) count[0] <= COUNT_PRESET[0];
        else if (preset) count[0] <= COUNT_PRESET[0];
        else if (counting) count[0] <= !count[0];

    //------------------------------------------------------------------------
    // Synchronizing the divider
    //------------------------------------------------------------------------

    // Kind 1 ends a second a clock sooner, kind 2 a clock later, and kind 3
    // restarts the divider on the GPS 1 PPS.  A kind's change from 0 asks for it,
    // and it is pending until a restart, or the end of the second.
    reg [1:0] gps_history = 2'b0;
    reg sync_wanted_before = 1'b0;
    reg sync_pending = 1'b0;
    reg restarting = 1'b0;
    wire second_done;
    wire sync_wanted = sync_kind != 2'd0;
    wire gps_edge = gps_history == 2'b01;
    wire restart = gps_edge && sync_pending && sync_kind == SYNC_RESTART;
    always @(posedge clk or negedge reset_n)
        if (!reset_n) begin
            gps_history <= 2'b0;
            sync_wanted_before <= 1'b0;
            sync_pending <= 1'b0;
            restarting <= 1'b0;
        end else begin
            gps_history <= {gps_history[0], gps_pps};
            sync_wanted_before <= sync_wanted;
            if (sync_pending) sync_pending <= !restart && !second_done;
            else sync_pending <= sync_wanted && !sync_wanted_before;
            restarting <= restart;
        end
    // The divider's upper counters are cleared directly, for a clock.
    wire divider_clear = restarting || !reset_n;

    //------------------------------------------------------------------------
    // The 1 PPS divider: 10,000,000 = 156.25 * 64 * 10 * 10 * 10
    //------------------------------------------------------------------------

    // The prescaler's periods are of 156, 157, 156 and 156 clocks, so four are
    // 625, and 64 are a tick; three decades count the ticks into the second.  A
    // pending step makes the second's last period a clock shorter or longer.
    // Kind 3 has the bits of both, which stops the prescaler there: the divider
    // waits for the GPS 1 PPS to restart it.
    reg [5:0] period = 6'd0;
    reg [3:0] decade_1 = 4'd0;
    reg [3:0] decade_2 = 4'd0;
    reg [3:0] decade_3 = 4'd0;      // Tenths of a second.
    wire long_period = period[1:0] == 2'd1;
    wire last_period = period == 6'd63;
    wire decades_full = decade_1 == 4'd9 && decade_2 == 4'd9 && decade_3 == 4'd9;
    wire step_wanted = last_period && decades_full && sync_pending;
    wire step_earlier = step_wanted && sync_kind[0];
    wire step_later = step_wanted && sync_kind[1];

    wire [1:0] quarter;
    wire [5:0] cycle;
    wire period_ends, next_period;
    prescaler prescale (
        .clk(clk), .reset_n(reset_n), .restart(restart), .shorter(step_earlier), .longer(long_period || step_later),
        .quarter(quarter), .cycle(cycle), .period_ends(period_ends), .next_period(next_period)
    );

    reg tick = 1'b0;                // One clock in 10,000, each millisecond.
    always @(posedge clk or negedge reset_n)
        if (!reset_n) tick <= 1'b0;
        else tick <= period_ends && last_period;

    function [3:0] next_digit(input [3:0] digit);
        next_digit = digit == 4'd9 ? 4'd0 : digit + 4'd1;
    endfunction
    wire carry_1 = tick && decade_1 == 4'd9;
    wire carry_2 = carry_1 && decade_2 == 4'd9;
    always @(posedge clk or posedge divider_clear)
        if (divider_clear) begin
            period <= 6'd0;
            decade_1 <= 4'd0;
            decade_2 <= 4'd0;
            decade_3 <= 4'd0;
        end else begin
            if (next_period) period <= period + 6'd1;
            if (tick) decade_1 <= next_digit(decade_1);
            if (carry_1) decade_2 <= next_digit(decade_2);
            if (carry_2) decade_3 <= next_digit(decade_3);
        end
    assign second_done = tick && decades_full;
    // The tap is decade_3's bit 2, High from 0.4 s to 0.8 s into the second.  A
    // restart on the very clock that raises it clears it at once, but in HP's
    // design, at its models' delays, that pulse still clocks the stop, so `restart`
    // is not looked at here.
    assign tap_rises = carry_2 && decade_3 == 4'd3;

    // The seconds, which the bus reads at every address.
    reg [3:0] seconds = 4'd0;
    always @(posedge clk or negedge reset_n)
        if (!reset_n) seconds <= 4'd0;
        else if (second_done) seconds <= seconds + 4'd1;

    //------------------------------------------------------------------------
    // The 1 PPS outputs
    //------------------------------------------------------------------------

    // The pulse holds itself through P83's own pad, so a load that pulls that
    // pad Low ends it on every pin.
    wire width_done;
    generate
        if (LONG_PPS) begin : long_pps
            // Until the third period begins.
            assign width_done = period[1];
        end else begin : short_pps
            // Until the second period's cycle 25, decoded by the bits it has set.
            reg late = 1'b0;
            always @(posedge clk or negedge reset_n)
                if (!reset_n) late <= 1'b0;
                else late <= (cycle & 6'd25) == 6'd25 && quarter[1];
            assign width_done = late && period[0];
        end
    endgenerate
    reg pps_output = 1'b0;
    always @(posedge clk or negedge reset_n)
        if (!reset_n) pps_output <= 1'b0;
        else pps_output <= second_done || (pps_pad && !width_done);
    assign pps = pps_output;

    //------------------------------------------------------------------------
    // Reads
    //------------------------------------------------------------------------

    // Address 0 is the status; 0x10 and 0x11 the converter's byte, inverted;
    // 0x12 to 0x17 the count; low nibble first.  Bit 4 of the address chooses
    // between the status and a nibble for bits 0 and 1 alone, and bit 3 zeroes
    // the nibble, so the status has the nibble's bits 2 and 3 under it.
    reg [3:0] nibble;
    always @*
        case (read_address[2:0])
            3'd0: nibble = ~converter[3:0];
            3'd1: nibble = ~converter[7:4];
            3'd2: nibble = count[3:0];
            3'd3: nibble = count[7:4];
            3'd4: nibble = count[11:8];
            3'd5: nibble = count[15:12];
            3'd6: nibble = count[19:16];
            default: nibble = count[23:20];
        endcase
    wire [3:0] shown = read_address[3] ? 4'd0 : nibble;
    wire [3:0] low_nibble = {shown[3:2], read_address[4] ? shown[1:0] : {started, stopped}};

    // HP's multiplexer carries two bits on each wire, in turn: bits 0 and 2
    // are taken on one clock in four, and bits 1 and 3 two clocks later.  So
    // the bus shows a change up to four clocks late, and not all bits at once.
    reg [1:0] bus_phase = 2'b0;
    reg [3:0] low_output = 4'd0;
    always @(posedge clk or negedge reset_n)
        if (!reset_n) begin
            bus_phase <= 2'b0;
            low_output <= 4'd0;
        end else begin
            bus_phase <= {bus_phase[0], !bus_phase[1]};
            if (bus_phase == 2'b01) {low_output[2], low_output[0]} <= {low_nibble[2], low_nibble[0]};
            if (bus_phase == 2'b10) {low_output[3], low_output[1]} <= {low_nibble[3], low_nibble[1]};
        end
    assign data = read && !select_n ? {seconds, low_output} : 8'hzz;
endmodule

// What a start sets off, once after each `clear`.  The start pulse, which charges
// the interpolator's ramp, begins with `started` itself, and then at clock edge
//    1   the pulse ends, the gate opens to let the interval be counted, and the
//        converter's write strobe begins;
//    9   the write strobe ends;
//   15   the read strobe begins, and stays.
// With `reference` the pulse is a clock longer, and all of this a clock later.
//
// Once `start_bit` has been High, the gate follows it instead.  The pulse waits
// for the gate to close.
module start_sequencer (
    input clk,
    input clear,
    input started,
    input start_bit,
    input reference,
    output start_pulse,
    output ramp_free,                   // Low, to hold the ramp discharged, until the first pulse or gate.
    output reg gate_open = 1'b0,
    output reg converter_write = 1'b0,
    output reg converter_read = 1'b0
);
    // The converter's steps, from edge 1 to 16, where the count is 0 again.
    reg [3:0] step = 4'd0;
    reg pulse_delayed = 1'b0;
    reg converting = 1'b0;
    wire stepping = (start_pulse && !reference) || pulse_delayed || converting;
    always @(posedge clk or posedge clear)
        if (clear) begin
            pulse_delayed <= 1'b0;
            converting <= 1'b0;
            step <= 4'd0;
            converter_write <= 1'b0;
            converter_read <= 1'b0;
        end else begin
            pulse_delayed <= start_pulse;
            converting <= converting ? !converter_read : pulse_delayed;
            if (stepping) step <= step + 4'd1;
            converter_write <= (converter_write || stepping) && step < 4'd8;
            if (step >= 4'd14) converter_read <= 1'b1;
        end

    // The pulse and the gate.
    reg pulse_done = 1'b0;
    reg start_bit_seen = 1'b0;
    assign start_pulse = started && !gate_open && !pulse_done;
    assign ramp_free = gate_open || start_pulse || pulse_done;
    always @(posedge clk or posedge clear)
        if (clear) begin
            pulse_done <= 1'b0;
            start_bit_seen <= 1'b0;
            gate_open <= 1'b0;
        end else begin
            if (stepping) pulse_done <= 1'b1;
            if (start_bit) start_bit_seen <= 1'b1;
            if (start_bit_seen) gate_open <= start_bit;
            else if (start_bit || stepping) gate_open <= 1'b1;
        end
endmodule

// Divides the clock by 156, or in a period with `longer` High to its end by 157,
// and with `shorter` by 155.  With both High the period does not end, but by
// `restart`.  `next_period` is High in the last clock of each period, and
// `period_ends` in the one before.
module prescaler (
    input clk,
    input reset_n,
    input restart,
    input longer,
    input shorter,
    output reg [1:0] quarter = 2'd0,
    output reg [5:0] cycle = 6'd0,
    output period_ends,
    output next_period
);
    // `cycle` counts fours of clocks and `quarter` is the clock in each.  A
    // period of 156 is cycles 0 to 38, and its last clock but one is quarter 2.
    wire last_quarter = (quarter == 2'd2 + longer - shorter) && !(longer && shorter);
    // 38 is decoded by the bits it has set, which no lower number has.  It shows
    // only if a wait for `restart` has left `cycle` past 38 when `longer` or
    // `shorter` is let go.
    localparam [5:0] LAST_CYCLE = 6'd38;
    assign period_ends = (cycle & LAST_CYCLE) == LAST_CYCLE && last_quarter;

    reg period_ended = 1'b0;
    assign next_period = period_ended || restart;
    reg cycle_clear = 1'b0;         // In a period's first clock.
    always @(posedge clk or negedge reset_n)
        if (!reset_n) begin
            period_ended <= 1'b0;
            quarter <= 2'd0;
            cycle_clear <= 1'b0;
        end else begin
            period_ended <= period_ends;
            quarter <= next_period ? 2'd0 : quarter + 2'd1;
            cycle_clear <= next_period;
        end

    wire cycle_clear_now = cycle_clear || !reset_n;
    always @(posedge clk or posedge cycle_clear_now)
        if (cycle_clear_now) cycle <= 6'd0;
        else if (quarter == 2'd3) cycle <= cycle + 6'd1;
endmodule

// The tops have the package's pins as ports, under the names that HP's
// decoded designs have them.  P17 is the alarm on the 58503A's board.
//
// The outputs with the fast slew rate, and the pull-ups on the converter's
// byte, which make it all ones if nothing drives it, are as HP's designs
// have them.

// The Z3805A's: the 1 PPS on four pins.
module z3805a_counter (
    output P2, input P3, input P4, input P5, input P6, input P7, input P8, input P9, input P10, input P11,
    (* SLEW = "FAST" *) output P14, output P16, input P17, (* SLEW = "FAST" *) output P45,
    inout P58, inout P59, inout P60, input P61, inout P62,
    inout P65, input P66, output P67, input P68, input P69, inout P70, inout P71, output P72, input P75,
    output P76, output P77, (* SLEW = "FAST" *) output P78, output P79, (* SLEW = "FAST" *) output P81, input P82,
    (* SLEW = "FAST" *) inout P83, output P84, input RESET
);
    pullup pull_up_3 (P3), pull_up_4 (P4), pull_up_5 (P5), pull_up_6 (P6);
    pullup pull_up_8 (P8), pull_up_9 (P9), pull_up_10 (P10), pull_up_11 (P11);
    interval_counter #(.LONG_PPS(1)) counter (
        .clk(P7), .reset_n(RESET), .gps_pps(P82),
        .select_n(P61), .read(P75), .address({P66, P68, P69}),
        .data({P58, P59, P60, P62, P65, P67, P70, P71}),
        .converter({P11, P10, P9, P8, P6, P5, P4, P3}),
        .converter_select_n(P2), .converter_write_n(P76), .converter_read_n(P77),
        .ramp_hold(P79), .start_pulse_n(P81), .started(P72),
        .pps(P78), .pps_pad(P83)
    );
    assign P83 = P78;
    assign P16 = P82;
    assign P84 = !P17;
    assign P14 = P78;
    assign P45 = P78;
endmodule

// The Z3801A's and the 58503A's: the 1 PPS on two, and the alarm passed on.
module z3801a_counter (
    output P2, input P3, input P4, input P5, input P6, input P7, input P8, input P9, input P10, input P11,
    output P14, output P16, input P17, inout P58, inout P59, inout P60, input P61, inout P62,
    inout P65, input P66, output P67, input P68, input P69, inout P70, inout P71, output P72, input P75,
    output P76, output P77, (* SLEW = "FAST" *) output P78, output P79, (* SLEW = "FAST" *) output P81, input P82,
    (* SLEW = "FAST" *) inout P83, output P84, input RESET
);
    pullup pull_up_3 (P3), pull_up_4 (P4), pull_up_5 (P5), pull_up_6 (P6);
    pullup pull_up_8 (P8), pull_up_9 (P9), pull_up_10 (P10), pull_up_11 (P11);
    interval_counter #(.LONG_PPS(0)) counter (
        .clk(P7), .reset_n(RESET), .gps_pps(P82),
        .select_n(P61), .read(P75), .address({P66, P68, P69}),
        .data({P58, P59, P60, P62, P65, P67, P70, P71}),
        .converter({P11, P10, P9, P8, P6, P5, P4, P3}),
        .converter_select_n(P2), .converter_write_n(P76), .converter_read_n(P77),
        .ramp_hold(P79), .start_pulse_n(P81), .started(P72),
        .pps(P78), .pps_pad(P83)
    );
    assign P83 = P78;
    assign P16 = P82;
    assign P84 = !P17;
    assign P14 = P17;
endmodule
