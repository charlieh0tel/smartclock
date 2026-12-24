/* Fails to compile if a structure's layout is not the image's. */
#include <stddef.h>
#include <stdint.h>
#include "smartclock_58501a.h"
#define AT(type, field, offset) \
  _Static_assert(offsetof(type, field) == (offset), #type "." #field)
#define SIZE(type, size) _Static_assert(sizeof(type) == (size), #type)
AT(loop_state, startup_step, 0x0e);
AT(loop_state, fine_interval, 0x1e);
AT(loop_state, diagnostic_step, 0x26);
AT(loop_state, gps_stage, 0x2a);
AT(loop_state, efc, 0x2e);
AT(loop_state, drift_ring, 0x34);
AT(loop_state, drift, 0x13a);
AT(loop_state, time_constant, 0x14e);
AT(loop_state, leap_known, 0x156);
AT(loop_state, holdover_seconds, 0x160);
SIZE(loop_state, 0x164);
SIZE(front_settings, 0x12);
AT(nv_settings_58501a, position, 0x12);
AT(nv_settings_58501a, leap_pending, 0x2e);
SIZE(nv_settings_58501a, 0x31);
SIZE(identification_record_58501a, 0x20);
SIZE(gps_message, 0x18);
SIZE(gps_task_counts, 0x26);
SIZE(gps_script_step_58501a, 6);
SIZE(oncore_message_58501a, 0x34);
AT(warm_start, loop, 0x39e);
AT(warm_start, front, 0x502);
SIZE(selftest_result_line, 0xe);
