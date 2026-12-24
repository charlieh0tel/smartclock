/* The 58501A prototype's loop task, pllp, 0x43b6c to 0x4403e, and the
 * leap second's settings, 0x43008. */
#include "firmware.h"

enum { LEAP_NONE_DATE = 0x07ca0101, LEAP_NONE_SECOND = 60, IDLE_PAUSE = 0x400 };

/* 0x43008: once the leap second is past. */
void leap_done_save(void) {
  if (leap_done == 0) {
    return;
  }
  nv_settings.leap_pending = 0;
  nv_settings.leap_last_second = LEAP_NONE_SECOND;
  nv_settings.leap_date = LEAP_NONE_DATE;
  if (nv_save() == 0) {
    log_write("EEPROM save of post leapsecond failed");
  }
  leap_done = 0;
}

static void survey_command(void) {
  if (nv_settings.position_hold != 0) {
    nv_settings.position_hold = 0;
    task_dmessage("Saving new position hold mode\r\n");
    if (nv_save() == 0) {
      log_write("EEPROM save of position hold mode failed");
    }
    survey_start_requested = 1;
  }
  survey_requested = 0;
}

static void output_delay_command(void) {
  nv_settings.output_delay = (float)output_delay_wanted * 1e-6f;
  if (nv_save() == 0) {
    log_write("EEPROM save of output delay failed");
  }
  output_delay_changed();
  output_delay_requested = 0;
}

/* One pass of the loop's stage, and the stage its result leads to. */
static void stage_run(uint8_t again) {
  uint8_t result;
  switch (loop.stage) {
    case LOOP_POWERUP:
      if (again == 0) {
        loop_flag_1014ea = 0;
        task_dmessage("PLL powerup\r\n");
      }
      result = loop_powerup(again);
      if (result == STAGE_DONE) {
        loop.stage = LOOP_STARTUP;
      } else if (result == STAGE_FAILED) {
        loop.stage = LOOP_HOLDOVER;
      }
      break;
    case LOOP_POWERUP_RECOVERY:
      if (again == 0) {
        task_dmessage("Went into powerup recovery\r\n");
      }
      result = loop_powerup_recovery(again);
      if (result == STAGE_DONE) {
        loop.stage = LOOP_HOLDOVER_RECOVERY;
      } else if (result == STAGE_FAILED) {
        loop.stage = LOOP_HOLDOVER;
      }
      break;
    case LOOP_HOLDOVER:
      if (again == 0) {
        task_dmessage("Went into holdover\r\n");
      }
      if (loop_holdover(again) == STAGE_DONE) {
        loop.stage = LOOP_HOLDOVER_RECOVERY;
      }
      break;
    case LOOP_HOLDOVER_RECOVERY:
      if (again == 0) {
        loop_flag_1014ea = 1;
        task_dmessage("Went into holdover recovery\r\n");
      }
      result = loop_holdover_recovery(again);
      if (result == STAGE_DONE) {
        loop.stage =
            loop.holdover_recovery_step == 2 ? LOOP_NORMAL : LOOP_STARTUP;
      } else if (result == STAGE_FAILED) {
        loop.stage = LOOP_HOLDOVER;
      }
      break;
    case LOOP_STARTUP:
      if (again == 0) {
        loop_flag_1014ea = 1;
        task_dmessage("Went into PLL startup\r\n");
      }
      result = loop_startup(again);
      if (result == STAGE_DONE) {
        loop.stage = LOOP_NORMAL;
      } else if (result == STAGE_FAILED) {
        loop.stage = LOOP_HOLDOVER;
      }
      break;
    case LOOP_NORMAL:
      if (again == 0) {
        task_dmessage("Went into PLL normal\r\n");
      }
      if (loop_normal(again) == STAGE_FAILED) {
        loop.stage = LOOP_HOLDOVER;
      }
      break;
    default:
      break;
  }
}

/* A request's answer from the GPS task, if there is one: the loop's own,
 * its console command's or a setting's. */
static void answer_take(uint8_t* discard) {
  gps_message message;
  loop_message_error = psos_request_x(plla_exchange, &message, 1, 0) & 0xff;
  if (loop_message_error != 0) {
    return;
  }
  if (message.result != 0) {
    loop_messages_failed++;
  }
  if (message.sender == SENDER_LOOP) {
    if (gps_ack_awaited == ACK_NONE) {
      loop_messages_unasked++;
    }
    gps_ack_code = message.result;
    gps_ack_ready = 1;
    if (*discard) {
      gps_ack_awaited = ACK_NONE;
      *discard = 0;
    } else if (gps_ack_awaited == ACK_CONSOLE) {
      gps_ack_awaited = ACK_NONE;
      task_dmessage("GPS command completed\r\n");
    }
  } else if (message.sender == SENDER_SETTINGS) {
    if (settings_request_outstanding == 0) {
      loop_messages_unasked++;
    } else {
      settings_request_outstanding = 0;
      psos_signal_v(task_scpi, SIGNAL_SETTING_DONE);
    }
  } else {
    loop_messages_unknown++;
  }
  loop_messages_received++;
}

/* The state a warm start takes up again, copied each pass. */
static void warm_start_keep(void) {
  boot_memcpy(&warm.front, &front, sizeof front);
  const uint32_t* from = (const uint32_t*)&gps;
  uint32_t* to = (uint32_t*)&warm.gps;
  for (int i = 0; i < (int)(sizeof warm.gps / sizeof *to); i++) {
    to[i] = from[i];
  }
  from = (const uint32_t*)&loop;
  to = (uint32_t*)&warm.loop;
  for (int i = 0; i < (int)(sizeof warm.loop / sizeof *to); i++) {
    to[i] = from[i];
  }
  warm.checksum = record_checksum(&warm, WARM_START_BYTES);
  warm.checksum_complement = ~warm.checksum;
}

/* 0x43b6c: the task.  After a warm start the stage is powerup recovery,
 * whatever it was; discard says the next answer is to a request the stage
 * that made it no longer waits for. */
void pllp_task(void) {
  int8_t last_stage = 0;
  uint8_t discard = 0;
  interval_keep_outliers = 0;
  loop_restart_requested = 0;
  gps_ack_code = 1;
  settings_request_outstanding = 0;
  gps_ack_awaited = ACK_NONE;
  survey_requested = 0;
  output_delay_wanted = 0;
  output_delay_requested = 0;
  output_frequency_requested = 0;
  survey_start_requested = 0;
  survey_stop_requested = 0;
  leap_done = 0;
  if (loop.stage == LOOP_INVALID) {
    loop.stage = LOOP_POWERUP;
  } else {
    loop.previous_stage = loop.stage;
    if (loop.stage != LOOP_POWERUP) {
      loop.stage = LOOP_POWERUP_RECOVERY;
    }
  }
  loop_phase_offset = 0.0f;
  counter_init();
  output_frequency_changed();
  output_delay_changed();
  loop_messages_sent = 0;
  loop_messages_received = 0;
  loop_messages_unasked = 0;
  loop_messages_unknown = 0;
  loop_messages_failed = 0;
  selftest_requested = -1;
  selftest_print_failures();
  for (;;) {
    if (loop_restart_requested != 0 || loop.stage == LOOP_INVALID) {
      pll_init();
      if (gps_ack_awaited != ACK_NONE) {
        discard = 1;
      }
      loop.stage = LOOP_POWERUP;
      last_stage = 0;
      loop_restart_requested = 0;
    }
    if (selftest_requested >= 0) {
      loop.stage = LOOP_DIAGNOSTIC;
    }
    if (survey_requested != 0) {
      survey_command();
    }
    if (output_delay_requested != 0) {
      output_delay_command();
    }
    if (output_frequency_requested != 0) {
      output_frequency_command();
    }
    uint8_t again = last_stage == (int8_t)loop.stage;
    if (!again) {
      last_stage = loop.stage;
      if (gps_ack_awaited == ACK_SEQUENCE) {
        discard = 1;
      }
    }
    switch (loop.stage) {
      case LOOP_DIAGNOSTIC:
        if (!again) {
          task_dmessage("Went into Diag\r\n");
        }
        if (gps_diag_sequence(again) == STAGE_DONE) {
          pll_init();
          if (gps_ack_awaited != ACK_NONE) {
            discard = 1;
          }
          loop.stage = LOOP_POWERUP;
        }
        break;
      case LOOP_IDLE:
        if (!again) {
          task_dmessage("Went into Idle\r\n");
        }
        psos_pause(IDLE_PAUSE);
        break;
      case LOOP_FATAL_ERROR:
        if (!again) {
          task_dmessage("Went into fatal error\r\n");
        }
        psos_pause(IDLE_PAUSE);
        break;
      case LOOP_POWERUP:
      case LOOP_POWERUP_RECOVERY:
      case LOOP_HOLDOVER:
      case LOOP_HOLDOVER_RECOVERY:
      case LOOP_STARTUP:
      case LOOP_NORMAL:
        stage_run(again);
        break;
      default:
        loop.stage = LOOP_POWERUP;
        psos_pause(IDLE_PAUSE);
        break;
    }
    loop.fpga_seconds = fpga_read_seconds();
    watchdog_pll++;
    if (leap_done != 0) {
      leap_done_save();
    }
    answer_take(&discard);
    gps_init_sequence();
    if (gps_command != 0 && gps_ack_awaited == ACK_NONE) {
      gps_command_send();
    }
    if (settings_request_outstanding == 0) {
      settings_serve(&settings_request_outstanding);
    }
    warm_start_keep();
    leds_update();
  }
}
