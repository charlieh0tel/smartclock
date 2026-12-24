/* Holds records.h's layouts to the offsets the image's code and tables
 * use; build.py compiles it over the header it puts together. */

#include SMARTCLOCK_H

#define CHECK_FIELD(type, field, offset) \
  _Static_assert(__builtin_offsetof(type, field) == (offset), #type "." #field)
#define CHECK_SIZE(type, size) _Static_assert(sizeof(type) == (size), #type)

CHECK_SIZE(gps_state, 0x4c0);
CHECK_FIELD(gps_state, time, 0x1);
CHECK_FIELD(gps_state, gmt_offset, 0x4);
CHECK_FIELD(gps_state, date, 0x8);
CHECK_FIELD(gps_state, position, 0xc);
CHECK_FIELD(gps_state, mask_angle, 0x1c);
CHECK_FIELD(gps_state, xdop_type, 0x24);
CHECK_FIELD(gps_state, ignored_satellites, 0x2c);
CHECK_FIELD(gps_state, almanac_update, 0x8e);
CHECK_FIELD(gps_state, ionospheric_correction, 0xa4);
CHECK_FIELD(gps_state, hold_position, 0xa6);
CHECK_FIELD(gps_state, hold_height_type, 0xb2);
CHECK_FIELD(gps_state, position_hold, 0xb4);
CHECK_FIELD(gps_state, altitude_hold, 0xbb);
CHECK_FIELD(gps_state, epoch_offset, 0xbe);
CHECK_FIELD(gps_state, pps_cable_delay, 0xc4);
CHECK_FIELD(gps_state, application_type, 0xc9);
CHECK_FIELD(gps_state, status_received, 0xcc);
CHECK_FIELD(gps_state, status_rate, 0xcd);
CHECK_FIELD(gps_state, status, 0xce);
CHECK_FIELD(gps_state, reference_qualified, 0x10e);
CHECK_FIELD(gps_state, visibility_received, 0x110);
CHECK_FIELD(gps_state, visibility, 0x112);
CHECK_FIELD(gps_state, xdop_table, 0x18d);
CHECK_FIELD(gps_state, almanac, 0x1da);
CHECK_FIELD(gps_state, leap_second_pending, 0x2aa);
CHECK_FIELD(gps_state, self_test, 0x2ac);
CHECK_FIELD(gps_state, extension, 0x2b4);
CHECK_FIELD(gps_state, fix_mode, 0x35c);
CHECK_FIELD(gps_state, receiver_id, 0x35e);
CHECK_FIELD(gps_state, average_count, 0x476);
CHECK_FIELD(gps_state, pps_dead, 0x4a0);
CHECK_FIELD(gps_state, surveying, 0x4a2);
CHECK_FIELD(gps_state, pps_check_disabled, 0x4a3);
CHECK_FIELD(gps_state, command_monitor_error, 0x4b0);
CHECK_FIELD(gps_state, status_monitor_enabled, 0x4b2);

CHECK_FIELD(gps_state, average_latitude, 0x47a);
CHECK_FIELD(gps_state, status_code, 0x49a);
CHECK_FIELD(gps_state, validation_start, 0x49c);
CHECK_FIELD(gps_state, receiver_health_failed, 0x4a4);
CHECK_FIELD(gps_state, command_monitor_query, 0x4a8);
CHECK_FIELD(gps_state, status_monitor_state, 0x4b3);
CHECK_FIELD(gps_state, status_last_time, 0x4b8);
CHECK_FIELD(gps_state, status_monitor_failed, 0x4be);

CHECK_SIZE(holdover_steering_state, 0x10);
CHECK_FIELD(holdover_steering_state, valid_seconds, 0x8);

CHECK_SIZE(gps_statistics, 0x32);

CHECK_SIZE(status_snapshot_record, 0x12c);
CHECK_FIELD(status_snapshot_record, satellites, 0x32);
CHECK_FIELD(status_snapshot_record, status_code, 0xf2);
CHECK_FIELD(status_snapshot_record, time, 0xf6);
CHECK_FIELD(status_snapshot_record, from_clock, 0x106);
CHECK_FIELD(status_snapshot_record, pps_cable_delay, 0x10a);
CHECK_FIELD(status_snapshot_record, position_source, 0x112);
CHECK_FIELD(status_snapshot_record, hardware_condition, 0x12a);

CHECK_SIZE(pll_state, 0x3d0);
CHECK_FIELD(pll_state, limit_applies, 0x12);
CHECK_FIELD(pll_state, recovery_state, 0x17);
CHECK_FIELD(pll_state, fine_index, 0x1a);
CHECK_FIELD(pll_state, fine_retries, 0x1c);
CHECK_FIELD(pll_state, fine_d, 0x1e);
CHECK_FIELD(pll_state, gps_diag_state, 0x26);
CHECK_FIELD(pll_state, leap_check_timer, 0x2a);
CHECK_FIELD(pll_state, leap_ack_state, 0x2e);
CHECK_FIELD(pll_state, hold_causes, 0x11);
CHECK_FIELD(pll_state, manual, 0x13);
CHECK_FIELD(pll_state, ti_limit_override, 0x14);
CHECK_FIELD(pll_state, aging_state, 0x22);
CHECK_FIELD(pll_state, gps_init_state, 0x28);
CHECK_FIELD(pll_state, leap_check_state, 0x2d);
CHECK_FIELD(pll_state, efc, 0x30);
CHECK_FIELD(pll_state, tfom, 0x34);
CHECK_FIELD(pll_state, predicted_uncertainty, 0x38);
CHECK_FIELD(pll_state, efc_history, 0x44);
CHECK_FIELD(pll_state, loop_time_constant, 0x3b2);
CHECK_FIELD(pll_state, led_gps_lock, 0x3be);
CHECK_FIELD(pll_state, led_holdover, 0x3bf);
CHECK_FIELD(pll_state, led_tmh_valid, 0x3c0);
CHECK_FIELD(pll_state, holdover_duration, 0x3c2);
CHECK_FIELD(pll_state, fpga_configuration, 0x3cb);
CHECK_FIELD(pll_state, fpga_loaded, 0x3cc);
CHECK_FIELD(pll_state, sync_requested, 0x3ce);

CHECK_SIZE(nv_settings_fields, 0xb7);
CHECK_FIELD(nv_settings_fields, elevation_mask, 0x2);
CHECK_FIELD(nv_settings_fields, antenna_delay, 0x6);
CHECK_FIELD(nv_settings_fields, douglas_duration, 0xa);
CHECK_FIELD(nv_settings_fields, douglas_duration_infinite, 0xe);
CHECK_FIELD(nv_settings_fields, holdover_status_threshold, 0x10);
CHECK_FIELD(nv_settings_fields, limit_threshold, 0x14);
CHECK_FIELD(nv_settings_fields, holdover_limit_threshold, 0x18);
CHECK_FIELD(nv_settings_fields, holdover_limit_state, 0x1c);
CHECK_FIELD(nv_settings_fields, douglas_state, 0x1d);
CHECK_FIELD(nv_settings_fields, position, 0x20);
CHECK_FIELD(nv_settings_fields, ignored_satellites, 0x2c);
CHECK_FIELD(nv_settings_fields, time_zone, 0x30);
CHECK_FIELD(nv_settings_fields, prediction_duration, 0x38);
CHECK_FIELD(nv_settings_fields, leap_date, 0x3c);
CHECK_FIELD(nv_settings_fields, leap_minute_length, 0x40);
CHECK_FIELD(nv_settings_fields, leap_pending, 0x44);
CHECK_FIELD(nv_settings_fields, status_enable, 0x46);
CHECK_FIELD(nv_settings_fields, status_positive_transition, 0x62);
CHECK_FIELD(nv_settings_fields, status_negative_transition, 0x76);
CHECK_FIELD(nv_settings_fields, questionable_user, 0x8a);
CHECK_FIELD(nv_settings_fields, serial_restricted, 0x8b);
CHECK_FIELD(nv_settings_fields, pulse_state, 0x8c);
CHECK_FIELD(nv_settings_fields, pulse_period, 0x8e);
CHECK_FIELD(nv_settings_fields, pulse_start_time, 0x92);
CHECK_FIELD(nv_settings_fields, pulse_start_date, 0x9e);
CHECK_FIELD(nv_settings_fields, field_aa, 0xaa);
CHECK_FIELD(nv_settings_fields, field_ae, 0xae);
CHECK_FIELD(nv_settings_fields, output_state, 0xaf);
CHECK_FIELD(nv_settings_fields, format_data, 0xb0);
CHECK_FIELD(nv_settings_fields, memory_save, 0xb1);
CHECK_FIELD(nv_settings_fields, douglas_state_powerup, 0xb2);
CHECK_FIELD(nv_settings_fields, tcode_format, 0xb3);
CHECK_FIELD(nv_settings_fields, gps_utc, 0xb4);
CHECK_FIELD(nv_settings_fields, pforth_at_startup, 0xb5);
CHECK_FIELD(nv_settings_fields, debug_output, 0xb6);

CHECK_SIZE(preserved_region_fields, 0x8ae);
CHECK_FIELD(preserved_region_fields, gps, 0x4);
CHECK_FIELD(preserved_region_fields, pll, 0x4c4);
CHECK_FIELD(preserved_region_fields, values, 0x894);
