// How each flip-flop and pin of HP's decoded designs is one of
// interval_counter.v's, and that the two are equal: prove.py shows every
// assertion here of every moment, whatever the pins do.
//
// `hp` and `ours` are the two designs, on the same pins, as prove.py makes
// them ready.  Each flip-flop is an output: HP's is TILE_QX or TILE_QY, by
// the logic block it is in.  A pin of both directions is NAME what comes in,
// NAME_out what the design drives, and NAME_on whether it does.

module mapping (
    input [84:1] pin,
    input reset_n
);
`include "nets.vh"

    //------------------------------------------------------------------------
    // Pins
    //------------------------------------------------------------------------

    // Those always driven; then those that a 3-state buffer drives: whether it
    // does, and what to, if it did.  The bus's low bits and the 1 PPS are
    // flip-flops that the pins show as they are.
`define SAME(PIN) assert(hp_``PIN == ours_``PIN);
`define SAME_BUFFER(PIN) \
        assert(hp_``PIN``_on == ours_``PIN``_on); \
        assert(hp_``PIN``_out == ours_``PIN``_out);
    always @* begin
        `SAME(P2) `SAME(P14) `SAME(P16) `SAME(P72) `SAME(P76) `SAME(P77) `SAME(P78) `SAME(P81) `SAME(P84) `SAME(P83_out)
`ifdef z3805a_counter
        `SAME(P45)
`endif
        `SAME_BUFFER(P58) `SAME_BUFFER(P59) `SAME_BUFFER(P60) `SAME_BUFFER(P62)
        `SAME_BUFFER(P65) `SAME_BUFFER(P67) `SAME_BUFFER(P70) `SAME_BUFFER(P71)
        `SAME_BUFFER(P79)
    end

    //------------------------------------------------------------------------
    // Registers
    //------------------------------------------------------------------------

    // Above bit 1 HP's count is a ripple of two-bit stages, whose flip-flops
    // run 00, 10, 11, 01 where the digit runs 1, 2, 3, 0: each takes the
    // other, one of them inverted, and a stage's clear makes its digit 1.  That
    // is, the digit's high bit is held as it is, and its low bit as whether the
    // two are the same.
    wire [23:0] ours_count_held;
    assign ours_count_held[1:0] = ours_count[1:0];
    genvar stage;
    generate
        for (stage = 1; stage < 12; stage = stage + 1) begin : stages
            assign ours_count_held[2 * stage + 1] = ours_count[2 * stage + 1];
            assign ours_count_held[2 * stage] = ours_count[2 * stage + 1] == ours_count[2 * stage];
        end
    endgenerate

    always @* begin
        // The port.
        assert({hp_FK_QX, hp_FK_QY, hp_HL_QY} == ours_write_history);
        assert(hp_FH_QX == !ours_test_mode);
        assert(hp_FH_QY == ours_preset);
        assert(hp_CG_QX == ours_start_bit);
        assert(hp_CG_QY == ours_reference);
        assert({hp_GL_QX, hp_FG_QY, hp_FG_QX, hp_FI_QY, hp_FI_QX} == ours_read_address);
        assert({hp_DI_QX, hp_DI_QY} == ours_sync_kind);
`ifdef z3805a_counter
        assert({hp_AL_QX, hp_AL_QY} == ours_bus_phase);
`else
        assert({hp_AL_QY, hp_AL_QX} == ours_bus_phase);
`endif
        // The start and the stop.
        assert(hp_CF_QX == ours_preset_delayed);
        assert(hp_AH_QY == ours_gps_start);
        assert(hp_CH_QY == ours_test_phase);
        assert(hp_BH_QY == ours_test_start);
        assert(hp_BH_QX == ours_test_stop);
        assert(hp_BI_QY == ours_sequencer_pulse_delayed);
        assert(hp_CH_QX == ours_sequencer_start_bit_seen);
        assert(hp_AI_QY == ours_sequencer_gate_open);
        assert(hp_BJ_QY == ours_sequencer_pulse_done);
        assert(hp_CI_QX == ours_tap_stop);
        assert({hp_DG_QY, hp_DG_QX, hp_CJ_QY, hp_CJ_QX} == ours_stopped_history);
        // The converter's sequence.
        assert(hp_BI_QX == ours_sequencer_converting);
        assert({hp_CL_QY, hp_CL_QX, hp_BK_QX, hp_BK_QY} == ours_sequencer_step);
        assert(hp_BL_QY == ours_sequencer_converter_write);
        assert(hp_BL_QX == ours_sequencer_converter_read);
        // The count.
        assert({hp_BE_QY, hp_BE_QX, hp_CD_QY, hp_CD_QX, hp_DC_QY, hp_DC_QX, hp_CB_QY, hp_CB_QX, hp_DB_QY, hp_DB_QX,
                hp_DD_QY, hp_DD_QX, hp_EE_QY, hp_EE_QX, hp_ED_QY, hp_ED_QX, hp_CC_QY, hp_CC_QX, hp_BD_QY, hp_BD_QX,
                hp_BC_QY, hp_BC_QX, hp_BB_QY, !hp_CF_QY} == ours_count_held);
        // The sync field.
`ifdef z3805a_counter
        assert({hp_DH_QY, hp_DH_QX} == ours_gps_history);
`else
        assert({hp_DH_QX, hp_DH_QY} == ours_gps_history);
`endif
        assert(hp_DJ_QY == ours_sync_wanted_before);
        assert(hp_EK_QX == ours_sync_pending);
        assert(hp_EJ_QX == ours_restarting);
        // The divider.
        assert({hp_GI_QY, hp_GI_QX} == ours_prescale_quarter);
        assert({hp_JI_QY, hp_IH_QX, hp_JH_QY, hp_JH_QX, hp_IG_QX, hp_IG_QY} == ours_prescale_cycle);
`ifdef z3805a_counter
        assert(hp_HJ_QY == ours_prescale_period_ended);
`else
        assert(hp_HK_QX == ours_prescale_period_ended);
        assert(hp_HJ_QX == ours_short_pps_late);
`endif
        assert(hp_FJ_QY == ours_prescale_cycle_clear);
        assert({hp_KK_QY, hp_KJ_QY, hp_KI_QX, hp_KI_QY, hp_KH_QY, hp_KH_QX} == ours_period);
        assert(hp_JK_QY == ours_tick);
        assert({hp_KG_QY, hp_KG_QX, hp_KF_QX, hp_KF_QY} == ours_decade_1);
        assert({hp_GF_QY, hp_GF_QX, hp_GE_QX, hp_GE_QY} == ours_decade_2);
        assert({hp_GG_QX, hp_HG_QY, hp_GG_QY, hp_HF_QY} == ours_decade_3);
        assert({hp_IL_QY, hp_IL_QX, hp_IK_QY, hp_IK_QX} == ours_seconds);
        // The induction needs it: the two differ in a decade past 9.
        assert(ours_decade_1 <= 4'd9 && ours_decade_2 <= 4'd9 && ours_decade_3 <= 4'd9);
    end

    //------------------------------------------------------------------------
    // Assumptions
    //------------------------------------------------------------------------

    // RESET is Low in the first moment.
    reg first = 1'b1;
    always @($global_clock) first <= 1'b0;
    always @* assume(!first || !reset_n);

    // No restart on the very clock edge that would raise the tap and change the
    // stop.  HP's tap then rises for as long as the restart takes to clear it, a
    // pulse with no place among settled moments.
    always @* assume(!(ours_restart && ours_tap_rises && ours_tap_stop != ours_started));
endmodule
