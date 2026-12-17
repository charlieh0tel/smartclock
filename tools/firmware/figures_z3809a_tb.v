// The Z3809A prototype's FPGA netlist, z3809a_fpga, which
// tools/fpga/netlist.py writes from the bitstream in its image, run for
// tools/firmware/figures_z3809a.py, which reads what it prints and
// checks docs/firmware/z3809a.md's simulated figures with it.
//
// It clocks P7 at 10 MHz, pulses RESET, writes register 2 with bit 5
// (the image's FPGA flag 10) set, and reads registers 0x11 to 0x13 every
// READ_INTERVAL, as fpga_read does (counter.md, "The register port").  It
// prints each read, with when it took the byte, and each edge of P41 and
// P72, then stops at STOP.
// The bus pins' roles are tools/fpga/58503a-z3801a_tb.v's, which the
// Z3809A's design configures as the 58503A's (z3809a.md, "The FPGA").
//
// One net is forced, and only at the start.  JH.G does not read JH's A
// input, but the model indexes every look-up table with A
// (tools/fpga/xc3000.v), and JH.A is KK.X, which JH.Y reaches through
// JI and KJ: a loop in the model, not in the logic, which Yosys's `check`
// reports.  At time zero every net in it is x, the index stays x, and
// the divider never leaves x.  JH.Y is held Low for its first FORCE_TIME,
// before the first clock edge and while RESET still holds every
// flip-flop clear, where the logic makes it Low too: JH.Y = LH.Y & LI.Y
// & KG.Y, and LH.Y is a cleared flip-flop.  After that it is the logic's.

`timescale 1ns / 1ps

module figures_z3809a_tb;
    localparam real CLOCK_PERIOD = 100.0;
    // A bus cycle, as tools/fpga/58503a-z3801a_tb.v's.
    localparam real BUS_CYCLE = 1000.0;
    localparam real SECOND = 1.0e9;
    localparam real FORCE_TIME = 10.0;
    // The reads' spacing, not a multiple of a millisecond so that they
    // fall at different points of one, and the run's end, past the
    // sixteenth pulse of P41.
    localparam real READ_INTERVAL = 7.3e6;
    localparam real STOP = 0.17 * SECOND;
    // Register 2 with bit 5 set: the image's flag 10, which gates P41.
    localparam [7:0] FLAG_10 = 8'h20;
    // Register 1's reference bit, as counter_configuration_init leaves it.
    localparam [7:0] REGISTER_1 = 8'h02;

    reg clock = 1'b0;
    reg reset_n = 1'b0;
    reg chip_select_n = 1'b1;
    reg read_write = 1'b1;
    reg [2:0] address = 3'd0;
    reg [7:0] data_out = 8'h00;
    reg data_drive = 1'b0;
    // The data bus, High where neither side drives it, as in
    // tools/fpga/58503a-z3801a_tb.v.
    tri1 [7:0] data;
    wire p2, p16, p35, p37, p38, p39, p41, p45, p72, p76, p77, p78, p79, p81, p83;

    assign data = data_drive ? data_out : 8'hzz;

    z3809a_fpga fpga (
        .P2(p2), .P3(1'b0), .P4(1'b0), .P5(1'b0), .P6(1'b0), .P7(clock), .P8(1'b0),
        .P9(1'b0), .P10(1'b0), .P11(1'b0),
        .P16(p16), .P17(1'b1), .P35(p35), .P37(p37), .P38(p38), .P39(p39), .P41(p41), .P45(p45),
        .P58(data[7]), .P59(data[6]), .P60(data[5]), .P61(chip_select_n),
        .P62(data[4]), .P65(data[3]), .P66(address[2]), .P67(data[2]),
        .P68(address[1]), .P69(address[0]), .P70(data[1]), .P71(data[0]),
        .P72(p72), .P75(read_write), .P76(p76), .P77(p77), .P78(p78),
        .P79(p79), .P81(p81), .P82(1'b0), .P83(p83),
        .RESET(reset_n)
    );

    always #(CLOCK_PERIOD / 2) clock = ~clock;

    task bus_write(input [1:0] register, input [7:0] value);
        begin
            address = {1'b0, register};
            read_write = 1'b0;
            data_out = value;
            data_drive = 1'b1;
            #(BUS_CYCLE / 4) chip_select_n = 1'b0;
            #(BUS_CYCLE) chip_select_n = 1'b1;
            #(BUS_CYCLE / 4) data_drive = 1'b0;
            read_write = 1'b1;
            #(BUS_CYCLE / 2);
        end
    endtask

    // fpga_read: the address into register 1's top five bits, a read of
    // the port, then register 1 back; `sampled` is when it took the byte.
    real sampled;
    task fpga_read(input [4:0] register, output [7:0] value);
        begin
            bus_write(2'd1, {register, REGISTER_1[2:0]});
            address = 3'd0;
            read_write = 1'b1;
            #(BUS_CYCLE / 4) chip_select_n = 1'b0;
            #(BUS_CYCLE) value = data;
            sampled = $realtime;
            chip_select_n = 1'b1;
            #(BUS_CYCLE / 2);
            bus_write(2'd1, REGISTER_1);
        end
    endtask

    always @(p41) if ($realtime > FORCE_TIME) $display("%0.1f P41 %b", $realtime, p41);
    always @(p72) if ($realtime > FORCE_TIME) $display("%0.1f P72 %b", $realtime, p72);

    reg [7:0] value;
    integer register;
    initial begin
        force fpga.JH_Y = 1'b0;
        #(FORCE_TIME) release fpga.JH_Y;
        #(10 * CLOCK_PERIOD - FORCE_TIME) reset_n = 1'b1;
        #(10 * CLOCK_PERIOD);
        bus_write(2'd1, REGISTER_1);
        bus_write(2'd2, FLAG_10);
        while ($realtime + READ_INTERVAL < STOP) begin
            #(READ_INTERVAL);
            for (register = 'h11; register <= 'h13; register = register + 1) begin
                fpga_read(register[4:0], value);
                $display("%0.1f read %02x %02x", sampled, register[7:0], value);
            end
        end
        #(STOP - $realtime);
        $finish;
    end
endmodule
