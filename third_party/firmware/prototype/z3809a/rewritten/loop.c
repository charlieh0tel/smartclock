/* The Z3809A prototype's disciplining loop where it differs from the Z3801A
 * 3543's: the stages pllp_task steps once a second, the task itself and the
 * measuring of the GPS-UTC offset, written by hand from the image
 * (docs/firmware/z3809a.md, "The loop").  The law and its gains are the
 * 3543's; what brings the loop back from holdover, and what a stage takes as
 * a failure, are not.  Each is checked against the image's by
 * check_modules.py.  Addresses are the Z3809A's. */

#include "firmware.h"

/* An acknowledgment's code, gps_ack_code: a reply's result, and the one
 * pllp_task gives an acknowledgment that never came. */
static const int8_t ACK_OK = GPS_RESULT_SUCCESS;
static const int8_t ACK_TIMED_OUT = GPS_RESULT_TIMEOUT;

/* Readings to a block of the loops' and holdover's steering, and the
 * same as a float. */
enum { BLOCK_SECONDS = 10 };
static const float BLOCK_LENGTH = 10.0f;

/* Readings before the clock is checked against GPS, and between checks
 * after a mismatch. */
enum { CLOCK_CHECK_DELAY = 25, CLOCK_RECHECK_DELAY = 2 };

/* Failed readings, pll.fine_retries, past which fine gives up. */
enum { MOST_RETRIES = 9 };

/* The EFC history's entries, a ring. */
enum { HISTORY_ENTRIES = 64, HISTORY_INDEX_MASK = HISTORY_ENTRIES - 1 };

/* An EFC history entry's time, the aging fit's unit. */
static const float HISTORY_ENTRY_SECONDS = 2700.0f;
static const float NANOSECONDS = 1e+09f;
static const float FIRST_TIME_CONSTANT = 150.0f;
/* The least TFOM of a locked loop and of holdover, s. */
static const float LOCKED_TFOM = 1e-06f;

/* PGP5 of GPT port GP, the outer oven's enable. */
enum { OUTER_OVEN_ENABLE = 0x20 };
enum { CPU_INTERRUPT_LEVEL_1 = 0x100 };

/* A date and time as the debug messages print them. */
typedef struct packed_date {
  uint16_t year;
  uint8_t month;
  uint8_t day;
} packed_date;

typedef struct now {
  packed_date date;
  time_of_day time;
} now;

static now now_read(void) {
  now read;

  get_date_time((uint32_t*)&read.date, &read.time);
  return read;
}

static uint32_t time_bits(time_of_day time) {
  uint32_t bits;

  memcpy(&bits, &time, sizeof bits);
  return bits;
}

static float absolute(float value) { return __builtin_fabsf(value); }

/* Adds the hold causes a missing GPS reference and a dead internal 1PPS
 * give; whether there is any. */
static bool hold_causes_check(void) {
  if (gps_reference_good == 0) {
    pll.hold_causes |= HOLD_CAUSE_GPS;
  }
  if (internal_pps_dead != 0) {
    pll.hold_causes |= HOLD_CAUSE_HARDWARE_FAILURE;
  }
  return pll.hold_causes != HOLD_CAUSE_NONE;
}

/* The EFC less its current term, the coefficient times the oscillator's
 * current. */
static float efc_less_current_term(float current) {
  return pll.efc - scpi_value_DIAGnostic_ROSCillator_TCOefficient * current;
}

/* Whether gps_leap_ack is at work, so that what else goes wrong waits. */
static bool leap_ack_busy(void) {
  return (int8_t)pll.leap_ack_state > PLL_LEAP_ACK_START &&
         (int8_t)pll.leap_ack_state < PLL_LEAP_ACK_DONE;
}

/* Enters holdover, its duration restarted but from recovery; manual when a
 * manual hold cause or no automatic recovery asks it (0x43730).  The 3543's
 * logs it; here pll_stage_status does. */
void enter_holdover(void) {
  if (pll.stage != PLL_STAGE_HOLDOVER_RECOVERY) {
    pll.holdover_duration = 0;
  }
  pll.manual = (pll.hold_causes & HOLD_CAUSE_MANUAL) != HOLD_CAUSE_NONE ||
               holdover_recovery_auto == 0;
  pll.stage = PLL_STAGE_HOLDOVER;
}

/* The EFC the aging fit predicts at the uptime, y in history entries: a +
 * b y, and c ln y past the first entry, and the current's term. */
static float predicted_efc(float current) {
  float age = (float)((double)(float)get_uptime() / 2700.0);

  if (age <= 1.0f) {
    return pll.efc_history.fit_b * age + pll.efc_history.fit_a +
           scpi_value_DIAGnostic_ROSCillator_TCOefficient * current;
  }
  double log_term = log((double)age) * (double)pll.efc_history.fit_c;
  double fitted =
      (double)(pll.efc_history.fit_b * age + pll.efc_history.fit_a) + log_term;

  return (float)((double)(scpi_value_DIAGnostic_ROSCillator_TCOefficient *
                          current) +
                 fitted);
}

/* Clears holdover's block. */
static void holdover_block_reset(void) {
  holdover_steering.ti_mean = 0.0f;
  holdover_steering.readings = 0;
  holdover_steering.seconds = 0;
  holdover_steering.field_06 = 0;
}

/* Holdover's first second. */
static void holdover_start(float current) {
  static const float AGING_LIMIT = 2e-09f;
  static const float AGING_LIMIT_PER_SECOND = 2.3148148e-14f;

  if (pll.efc_history.fit_a == 0.0f) {
    pll.efc_history.fit_a = efc_less_current_term(current);
  }
  bool history_full = ((pll.efc_history.stop_ptr + 1) & HISTORY_INDEX_MASK) ==
                      pll.efc_history.start_ptr;

  holdover_steering.aging_limit =
      pll.aging_state == PLL_AGING_COLLECTING && history_full
          ? AGING_LIMIT_PER_SECOND
          : AGING_LIMIT;
  holdover_steering.valid_seconds = 0;
  pll.limit_applies =
      (pll.hold_causes & HOLD_CAUSE_TI_LIMIT_EXCEEDED) != HOLD_CAUSE_NONE;
  interval_next_reading(INTERVAL_ARM_CALIBRATE, NULL);
  get_date_time(&pll.holdover_start_date,
                (time_of_day*)&pll.holdover_start_time);
  pll.holdover_state = PLL_HOLDOVER_HOLDING;
  holdover_block_reset();
}

/* The hold causes after a block with the GPS reference good: a whole block
 * of valid readings clears those the loop set.  The TI limit is kept only by
 * a holdover it began, while the block's mean is not within the TFOM of it.
 * The 3543's takes the block's largest TI, against the limit and a frequency
 * tolerance over the holdover's age, whatever began it unless it is long. */
static void holdover_causes_update(void) {
  if (internal_pps_dead != 0) {
    pll.hold_causes |= HOLD_CAUSE_HARDWARE_FAILURE;
    return;
  }
  if (gps_reference_good == 0) {
    pll.hold_causes |= HOLD_CAUSE_GPS;
    return;
  }
  if (holdover_steering.readings != BLOCK_SECONDS) {
    return;
  }
  pll.hold_causes &=
      ~(HOLD_CAUSE_GPS | HOLD_CAUSE_TI_ERROR | HOLD_CAUSE_HARDWARE_FAILURE);
  interval_mean_flag = 1;
  interval_mean = holdover_steering.ti_mean;
  if (pll.limit_applies != 0 && pll.ti_limit_override == 0 &&
      nv_settings.holdover_limit_state == HOLDOVER_LIMIT_ON &&
      pll.tfom + nv_settings.holdover_limit_threshold <=
          absolute(holdover_steering.ti_mean)) {
    pll.hold_causes |= HOLD_CAUSE_TI_LIMIT_EXCEEDED;
  } else {
    pll.hold_causes &= ~HOLD_CAUSE_TI_LIMIT_EXCEEDED;
  }
}

/* The holdover stage: each 10 seconds steers the EFC by the aging fit,
 * takes the TFOM from the predicted uncertainty and the holdover's age, and
 * the hold causes from the TI; done once none is left and the holdover is
 * not manual (0x43768). */
pll_stage_result holdover(bool same_stage) {
  static const float SECONDS_PER_DAY_SQUARED = 7.46496e+09f;
  float ti;
  float current = adc_average(ADC_CURRENT);

  if (!same_stage || (int8_t)pll.holdover_state > PLL_HOLDOVER_HOLDING) {
    pll.holdover_state = PLL_HOLDOVER_START;
  }
  if (pll.holdover_state != PLL_HOLDOVER_HOLDING) {
    holdover_start(current);
    return PLL_STAGE_RESULT_RUNNING;
  }
  pll.holdover_duration++;
  if (pll.holdover_duration > (uint32_t)nv_settings.holdover_status_threshold &&
      holdover_duration_exceeded == 0) {
    holdover_duration_exceeded = 1;
    pwma_force_level(1);
    status_happening(STATUS_HOLDOVER_THRESHOLD_SET);
  }
  if (interval_next_reading(INTERVAL_ARM_CALIBRATE, &ti) == 0) {
    if (gps_pps_dead == 0 && internal_pps_dead == 0) {
      task_dmessage("holdover - Error with measurement\r\n");
    }
  } else {
    holdover_steering.valid_seconds++;
    if (gps_reference_good != 0) {
      holdover_steering.ti_mean += ti / BLOCK_LENGTH;
      holdover_steering.readings++;
    }
  }
  holdover_steering.seconds++;
  if (holdover_steering.seconds < BLOCK_SECONDS) {
    return PLL_STAGE_RESULT_RUNNING;
  }
  float duration = (float)pll.holdover_duration;

  pll.tfom = pll.predicted_uncertainty * 2.0f / SECONDS_PER_DAY_SQUARED *
             (duration * duration) * 0.5f;
  if (LOCKED_TFOM > pll.tfom) {
    pll.tfom = LOCKED_TFOM;
  }
  pll.efc = efc_clamp(predicted_efc(current));
  if (holdover_steering.readings != BLOCK_SECONDS &&
      holdover_steering.readings != 0) {
    holdover_steering.ti_mean *=
        BLOCK_LENGTH / (float)(uint32_t)holdover_steering.readings;
  }
  if (pll_debug_enabled != 0) {
    char message[100];
    now at = now_read();

    debug_sprintf(
        message,
        "%d/%d/%d %02d:%02d:%02d efc= %d ti= %.1f hold= 0 curr= %.2f\r\n",
        at.date.month, at.date.day, at.date.year, at.time.hour, at.time.minute,
        at.time.second, (int32_t)pll.efc,
        (double)(holdover_steering.ti_mean * NANOSECONDS), (double)current);
    task_dmessage(message);
  }
  holdover_causes_update();
  bool done = pll.manual == 0 && pll.hold_causes == HOLD_CAUSE_NONE;

  holdover_block_reset();
  if (!done) {
    return PLL_STAGE_RESULT_RUNNING;
  }
  pll.ti_limit_override = 0;
  return PLL_STAGE_RESULT_DONE;
}

/* Whether the clock's GPS date and time are gps.status's; on a mismatch,
 * the second in a row sets the clock from GPS (0x43bf4).  A match leaves
 * clock_gps_mismatch as it was, where the 3543's clears it: so after one
 * mismatch that did not last, the next, however late, sets the clock, and
 * powerup and holdover_recovery, which wait for the flag to clear once a
 * check near a leap second has set it, wait for that next one. */
uint8_t clock_check_against_gps(void) {
  uint32_t date;
  time_of_day time;

  if (!get_gps_datetime(&date, &time) &&
      oncore_date_pack(gps.status.date) == date &&
      time_bits(time) == time_bits(gps.status.time)) {
    return 1;
  }
  bool second_mismatch = clock_gps_mismatch != 0;

  if (second_mismatch) {
    clock_set(gps.status.time, oncore_date_pack(gps.status.date));
    status_happening(STATUS_TIME_SET);
  }
  clock_gps_mismatch = !second_mismatch;
  return 0;
}

/* The waiting state of holdover_recovery: a good reading goes on.  After
 * fewer than 350 seconds of holdover with a valid TI, one below 500 ns goes
 * straight to the clock's check, the EFC, the time constant and the phase
 * left as they are; else fine sets the frequency.  For a loop that had its
 * whole time constant the state is first set to PLL_RECOVERY_DIRECT, by
 * which pllp_task would go to the normal loop, but the next instruction
 * sets it again. */
static pll_stage_result recovery_wait(void) {
  static const float SHORT_HOLDOVER = 350.0f;
  static const double CLOSE_TI = 5e-07;
  enum { MOST_FAILURES = 5 };
  float ti;

  if (interval_next_reading(INTERVAL_ARM_CALIBRATE, &ti) == 0) {
    task_dmessage("holdover recovery - Error with measurement\r\n");
    holdover_steering.seconds++;
    if (holdover_steering.seconds > MOST_FAILURES) {
      pll.hold_causes |= HOLD_CAUSE_TI_ERROR;
      return PLL_STAGE_RESULT_FAILED;
    }
    return PLL_STAGE_RESULT_RUNNING;
  }
  if ((float)holdover_steering.valid_seconds < SHORT_HOLDOVER &&
      (double)absolute(ti) < CLOSE_TI) {
    if (pll.loop_time_constant >= max_loop_time) {
      pll.efc_base = pll.efc;
      pll.recovery_state = PLL_RECOVERY_DIRECT;
    }
    pll.recovery_state = PLL_RECOVERY_CLOCK_CHECK;
    return PLL_STAGE_RESULT_RUNNING;
  }
  pll.fine_state = PLL_FINE_START;
  pll.recovery_state = PLL_RECOVERY_FINE;
  return PLL_STAGE_RESULT_RUNNING;
}

/* Has the GPS-UTC offset measured. */
static void recovery_measure_offset(void) {
  pll.recovery_state = PLL_RECOVERY_LEAP_ACK;
  pll.leap_ack_state = PLL_LEAP_ACK_START;
}

/* The holdover recovery stage: from a good reading either straight to the
 * clock's check or through fine (recovery_wait); the clock checked against
 * GPS, and the GPS-UTC offset measured if a check set the clock or it is not
 * known (0x43c74).  A hold cause fails it, but while the offset is being
 * measured. */
pll_stage_result holdover_recovery(bool same_stage) {
  pll_stage_result result = PLL_STAGE_RESULT_RUNNING;

  if (!same_stage || (int8_t)pll.recovery_state > PLL_RECOVERY_CLOCK_CHECK) {
    pll.recovery_state = PLL_RECOVERY_WAITING;
    holdover_steering.seconds = 0;
    clock_gps_mismatch = 0;
  }
  switch (pll.recovery_state) {
    case PLL_RECOVERY_FINE:
      pll.loop_time_constant = FIRST_TIME_CONSTANT;
      result = fine();
      if (result == PLL_STAGE_RESULT_DONE) {
        pll.recovery_state = PLL_RECOVERY_CLOCK_CHECK;
        result = PLL_STAGE_RESULT_RUNNING;
      }
      break;
    case PLL_RECOVERY_CHECK_DELAY:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      pll.recovery_countdown--;
      if (pll.recovery_countdown != 0) {
        break;
      }
      clock_check_against_gps();
      if (clock_gps_mismatch != 0) {
        pll.recovery_countdown = CLOCK_RECHECK_DELAY;
      } else {
        recovery_measure_offset();
      }
      break;
    case PLL_RECOVERY_LEAP_ACK:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      if ((int8_t)pll.gps_init_state > PLL_GPS_INIT_HOLD_OFF_ACK &&
          gps_leap_ack(&pll.leap_ack_state) == PLL_STAGE_RESULT_DONE) {
        pll.recovery_state = PLL_RECOVERY_CLOCK_CHECK;
      }
      break;
    case PLL_RECOVERY_CLOCK_CHECK:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      if (clock_check_against_gps() != 0) {
        result = PLL_STAGE_RESULT_DONE;
      } else if (clock_gps_mismatch == 0) {
        recovery_measure_offset();
      }
      break;
    default:
      result = recovery_wait();
      break;
  }
  pll.holdover_duration++;
  if (pll.holdover_duration > (uint32_t)nv_settings.holdover_status_threshold) {
    holdover_duration_exceeded = 1;
    pwma_force_level(1);
  }
  if (hold_causes_check() &&
      (pll.recovery_state != PLL_RECOVERY_LEAP_ACK || !leap_ack_busy())) {
    result = PLL_STAGE_RESULT_FAILED;
  }
  if (result != PLL_STAGE_RESULT_DONE) {
    return result;
  }
  if (leap_second_near() != 0) {
    pll.recovery_state = PLL_RECOVERY_CHECK_DELAY;
    pll.recovery_countdown = CLOCK_CHECK_DELAY;
    return PLL_STAGE_RESULT_RUNNING;
  }
  if (get_gps_utc_offset(NULL) == 0) {
    recovery_measure_offset();
    return PLL_STAGE_RESULT_RUNNING;
  }
  return PLL_STAGE_RESULT_DONE;
}

/* Clears a loop's block of readings. */
static void block_reset(void) {
  loop_steering.ti_sum = 0.0f;
  loop_steering.readings = 0;
  loop_steering.seconds = 0;
  loop_steering.measurement_failed = 0;
}

/* A loop's one-second reading, summed into the block within the hold
 * threshold and printed past it; and, with GPS, the clock checked against
 * it at second 14 or after a mismatch.  A reading that failed with both
 * 1PPS good is a measurement failure. */
static void block_add(uint8_t valid, float ti, const char* failure_message) {
  enum { CHECK_SECOND = 14, SECOND_MASK = 0xff };

  if (valid == 0) {
    if (internal_pps_dead == 0 && gps_pps_dead == 0) {
      task_dmessage(failure_message);
      loop_steering.measurement_failed = 1;
    }
    return;
  }
  if (absolute(ti) < nv_settings.holdover_limit_threshold ||
      nv_settings.holdover_limit_state != HOLDOVER_LIMIT_ON) {
    loop_steering.ti_sum += ti;
    loop_steering.readings++;
  } else if (debug_enabled != 0) {
    char message[100];
    now at = now_read();

    debug_sprintf(message, "%d/%d/%d %02d:%02d:%02d TI result: %.1fns\r\n",
                  at.date.month, at.date.day, at.date.year, at.time.hour,
                  at.time.minute, at.time.second, (double)(ti * NANOSECONDS));
    task_dmessage(message);
  }
  if (gps_reference_good != 0 &&
      (clock_gps_mismatch != 0 ||
       (get_gps_time() & SECOND_MASK) == CHECK_SECOND)) {
    clock_check_against_gps();
  }
}

/* A block's mean into loop_steering.ti_sum and interval_mean; false, with a
 * hold cause, when no reading was summed: a TI error if one failed, else
 * every one was past the hold threshold. */
static bool block_mean(void) {
  if (loop_steering.readings == 0) {
    loop_steering.ti_sum = 0.0f;
    interval_mean_flag = 0;
    pll.hold_causes |= loop_steering.measurement_failed == 0
                           ? HOLD_CAUSE_TI_LIMIT_EXCEEDED
                           : HOLD_CAUSE_TI_ERROR;
    return false;
  }
  loop_steering.ti_sum /= (float)(uint32_t)loop_steering.readings;
  interval_mean_flag = 1;
  interval_mean = loop_steering.ti_sum;
  return true;
}

/* The loops' gains from a time constant. */
typedef struct loop_gains {
  float proportional;
  float integral;
  float filter_weight;
} loop_gains;

static loop_gains gains_for(float time_constant) {
  return (loop_gains){
      .proportional = efc_gains.reciprocal_ti / time_constant,
      .integral =
          efc_gains.reciprocal_tau / time_constant / time_constant / 4.0f,
      .filter_weight = 29.75f / time_constant,
  };
}

/* Steers the EFC from a block's mean, and starts the next block: the TI
 * less its setpoint filtered into pll.ti_filtered, that integrated with the
 * aging fit's slope now, b + c / y, bounded by the step limit, and the EFC
 * set from the filtered TI, the base, the integral and the oscillator's
 * current. */
static void steer(loop_gains gains, float current, float time_constant) {
  float error = loop_steering.ti_sum - ti_setpoint;

  pll.ti_filtered = (1.0f - gains.filter_weight) * pll.ti_filtered +
                    gains.filter_weight * error;
  float now_seconds = (float)get_uptime();
  float slope = pll.efc_history.fit_c * HISTORY_ENTRY_SECONDS / now_seconds +
                pll.efc_history.fit_b;

  if (slope > efc_gains.step_limit) {
    slope = efc_gains.step_limit;
  } else if (-efc_gains.step_limit > slope) {
    slope = -efc_gains.step_limit;
  }
  loop_steering.integral +=
      (slope / gains.integral / HISTORY_ENTRY_SECONDS + pll.ti_filtered) *
      gains.integral * BLOCK_LENGTH;
  pll.efc = efc_clamp(gains.proportional * pll.ti_filtered + pll.efc_base +
                      loop_steering.integral +
                      scpi_value_DIAGnostic_ROSCillator_TCOefficient * current);
  if (pll_debug_enabled != 0) {
    char message[100];
    now at = now_read();

    debug_sprintf(
        message,
        "%d/%d/%d %02d:%02d:%02d efc= %d ti= %.1f loop= %d curr= %.2f\r\n",
        at.date.month, at.date.day, at.date.year, at.time.hour, at.time.minute,
        at.time.second, (int32_t)pll.efc,
        (double)(loop_steering.ti_sum * NANOSECONDS), (int32_t)time_constant,
        (double)current);
    task_dmessage(message);
  }
  block_reset();
}

/* Adds to the integral the filtered TI's change of scale as the time
 * constant goes from previous to its value. */
static void integral_rescale(float previous) {
  float scale = 1.0f / previous + -1.0f / pll.loop_time_constant;

  loop_steering.integral += efc_gains.reciprocal_ti * pll.ti_filtered * scale;
}

/* startup_pll's step of its state after a block; done once the time
 * constant is max_loop_time. */
static pll_stage_result startup_step(pll_stage_result result) {
  enum { SETTLED_BLOCKS = 15, FIRST_ENTRIES = 3 };
  static const double SETTLED_TI = 1.5e-07;
  static const float STEP = 5.0f;

  switch (pll.startup_state) {
    case PLL_STARTUP_SETTLING:
      if (loop_steering.settled_blocks < SETTLED_BLOCKS) {
        if ((double)absolute(loop_steering.ti_sum) < SETTLED_TI) {
          loop_steering.settled_blocks++;
        } else {
          loop_steering.settled_blocks = 0;
        }
      } else if (pll.aging_state == PLL_AGING_COLLECTING) {
        pll.startup_state = PLL_STARTUP_LENGTHENING;
      } else {
        pll.tfom = LOCKED_TFOM;
        pll.efc_history.loop_settled = 1;
        pll.startup_state = PLL_STARTUP_WAITING_FOR_HISTORY;
      }
      break;
    case PLL_STARTUP_WAITING_FOR_HISTORY:
      if (pll.efc_history.stop_ptr == FIRST_ENTRIES &&
          pll.efc_history.start_ptr == 0) {
        pll.startup_state = PLL_STARTUP_LENGTHENING;
      }
      break;
    case PLL_STARTUP_LENGTHENING:
      if (max_loop_time + -STEP > pll.loop_time_constant) {
        pll.loop_time_constant += STEP;
        integral_rescale(pll.loop_time_constant + -STEP);
      } else if (result != PLL_STAGE_RESULT_FAILED) {
        pll.loop_time_constant = max_loop_time;
        integral_rescale(max_loop_time + -STEP);
        result = PLL_STAGE_RESULT_DONE;
      }
      break;
    default:
      break;
  }
  return result;
}

/* The start-up loop: steers each 10 seconds with a time constant that,
 * once 15 blocks in a row are within 150 ns and the EFC history has its
 * first entries, grows 5 s a block to max_loop_time (0x43f5a). */
pll_stage_result startup_pll(bool same_stage) {
  pll_stage_result result = PLL_STAGE_RESULT_RUNNING;
  float ti;
  float current = adc_average(ADC_CURRENT);

  if (!same_stage || (int8_t)pll.startup_state > PLL_STARTUP_LENGTHENING) {
    pll.ti_filtered = 0.0f;
    loop_steering.integral = 0.0f;
    pll.efc_base = efc_less_current_term(current);
    block_reset();
    loop_steering.settled_blocks = 0;
    interval_next_reading(INTERVAL_ARM_CALIBRATE, NULL);
    pll.startup_state = PLL_STARTUP_SETTLING;
  } else {
    uint8_t valid = interval_next_reading(INTERVAL_ARM_CALIBRATE, &ti);

    block_add(valid, ti, "startup_pll - Error with measurement\r\n");
    loop_steering.seconds++;
    if (loop_steering.seconds >= BLOCK_SECONDS) {
      if (!block_mean()) {
        result = PLL_STAGE_RESULT_FAILED;
      }
      result = startup_step(result);
      steer(gains_for(pll.loop_time_constant), current, pll.loop_time_constant);
    }
  }
  return hold_causes_check() ? PLL_STAGE_RESULT_FAILED : result;
}

/* The normal loop: the start-up loop's at max_loop_time, its gains kept in
 * loop_steering (0x44598). */
pll_stage_result pll_normal(bool same_stage) {
  float ti;
  float current = adc_average(ADC_CURRENT);

  if (!same_stage || (int8_t)pll.normal_state > PLL_NORMAL_RUNNING) {
    pll.tfom = LOCKED_TFOM;
    block_reset();
    interval_next_reading(INTERVAL_ARM_CALIBRATE, NULL);
    pll.normal_state = PLL_NORMAL_RUNNING;
    loop_gains gains = gains_for(max_loop_time);

    loop_steering.proportional_gain = gains.proportional;
    loop_steering.integral_gain = gains.integral;
    loop_steering.filter_weight = gains.filter_weight;
    loop_steering.integral = 0.0f;
    pll.efc_base = efc_less_current_term(current);
  } else {
    uint8_t valid = interval_next_reading(INTERVAL_ARM_CALIBRATE, &ti);

    block_add(valid, ti, "pll_normal - Error with measurement\r\n");
    loop_steering.seconds++;
    if (loop_steering.seconds >= BLOCK_SECONDS) {
      block_mean();
      loop_gains gains = {
          .proportional = loop_steering.proportional_gain,
          .integral = loop_steering.integral_gain,
          .filter_weight = loop_steering.filter_weight,
      };

      steer(gains, current, max_loop_time);
    }
  }
  return hold_causes_check() ? PLL_STAGE_RESULT_FAILED
                             : PLL_STAGE_RESULT_RUNNING;
}

/* Syncs the outputs to GPS when a sync is asked for, or, in any stage,
 * when the TI passes the limit threshold; whether it did (0x44bd2).  The
 * 3543's looks at the TI in power-up alone. */
uint8_t sync_perform(float ti) {
  if (pll.sync_requested == 0 &&
      !(absolute(ti) > nv_settings.limit_threshold)) {
    return 0;
  }
  sync_request(COUNTER_SYNC_FULL, 1);
  pll.sync_requested = 0;
  if (pll_debug_enabled != 0) {
    task_dmessage("Peforming sync\r\n");
  }
  return 1;
}

/* A failed reading of fine's: failed past the most retries. */
static pll_stage_result fine_retry(const char* message) {
  task_dmessage(message);
  pll.fine_retries++;
  return pll.fine_retries > MOST_RETRIES ? PLL_STAGE_RESULT_FAILED
                                         : PLL_STAGE_RESULT_RUNNING;
}

/* Starts fine's line again from its first reading. */
static void fine_line_reset(void) {
  pll.fine_index = 1;
  fine_sum_i = 0.0f;
  fine_sum_i_squared = 0.0f;
  fine_sum_ti = 0.0f;
  fine_sum_i_ti = 0.0f;
}

/* Adds reading i, pll.fine_d, to fine's least-squares line through the
 * readings against their index: the slope fine_y0, a fractional frequency,
 * and the intercept fine_x0. */
static void fine_line_add(void) {
  uint32_t i = pll.fine_index;

  fine_readings[i - 1] = pll.fine_d;
  fine_sum_i += (float)(int32_t)i;
  fine_sum_i_squared += (float)(int32_t)(i * i);
  fine_sum_ti += pll.fine_d;
  fine_sum_i_ti += (float)i * pll.fine_d;
  fine_y0 = fine_sum_i * fine_sum_i - (float)i * fine_sum_i_squared;
  if (fine_y0 == 0.0f) {
    fine_y0 = 0.0f;
  } else {
    fine_y0 = (fine_sum_i * fine_sum_ti - (float)i * fine_sum_i_ti) / fine_y0;
  }
  fine_x0 = (fine_sum_ti - fine_sum_i * fine_y0) / (float)i;
  if (pll_debug_enabled != 0) {
    char message[80];

    debug_sprintf(message, "i= %d, ti= %.1f, y0= %.2e, x0= %.2e\r\n", i,
                  1000000000.0 * (double)pll.fine_d, (double)fine_y0,
                  (double)fine_x0);
    task_dmessage(message);
  }
}

/* Slews the phase toward a TI: done within 100 ns, else fine_sync_adjust's
 * steps, one a second, or a slew again when it is 300 ns or more off. */
static pll_stage_result fine_slew(float ti) {
  enum { TOO_FAR = 4 };

  pll.fine_index = fine_sync_adjust(ti);
  if (pll.fine_index == 0) {
    return PLL_STAGE_RESULT_DONE;
  }
  if (pll.fine_index < TOO_FAR) {
    pll.fine_state = PLL_FINE_FINE_SLEW;
  } else {
    pll.fine_retries = 0;
    pll.fine_state = PLL_FINE_SLEW;
  }
  return PLL_STAGE_RESULT_RUNNING;
}

/* After the readings: a frequency within 2e-9 slews the phase; any other
 * moves the EFC by it and, if the TI asks, syncs.  The 3543's fails, out of
 * power-up, on a TI past holdover's limit and on a frequency past its
 * tolerance. */
static pll_stage_result fine_frequency(void) {
  static const float PER_SECOND = 0.02f;
  static const float SLEW_FREQUENCY = 2e-09f;

  pll.fine_d -= (float)interval_reading.value;
  pll.fine_d *= PER_SECOND;
  if (absolute(fine_y0) < SLEW_FREQUENCY) {
    return fine_slew((float)interval_reading.value);
  }
  pll.efc = efc_clamp(fine_y0 * efc_gains.reciprocal_fine + pll.efc);
  if (pll_debug_enabled != 0) {
    char message[80];

    debug_sprintf(message, "y0 = %f, efc =  %d\r\n",
                  (double)(fine_y0 * NANOSECONDS), (int32_t)pll.efc);
    task_dmessage(message);
  }
  pll.fine_state = sync_perform((float)interval_reading.value) != 0
                       ? PLL_FINE_SYNC_1
                       : PLL_FINE_SYNC_2;
  return PLL_STAGE_RESULT_RUNNING;
}

/* The fine frequency setting: syncs the outputs if the TI asks, fits a line
 * to 50 readings, then moves the EFC by its slope and measures again, or
 * slews the phase once the slope is within 2e-9 (0x45000). */
pll_stage_result fine(void) {
  enum { READINGS = sizeof fine_readings / sizeof fine_readings[0] };
  static const float BAD_TI = 3e-07f;
  pll_stage_result result = PLL_STAGE_RESULT_RUNNING;

  if (pll.sync_requested != 0 && pll.fine_state != PLL_FINE_FINE_SLEW) {
    pll.fine_state = PLL_FINE_SYNC_MEASURE;
  }
  switch (pll.fine_state) {
    case PLL_FINE_SYNC_MEASURE:
      interval_wait_reading();
      if (interval_reading.valid == 0) {
        result = fine_retry("fine-sync - Error with measurement\r\n");
      } else {
        pll.fine_retries = 0;
        pll.fine_state = sync_perform((float)interval_reading.value) != 0
                             ? PLL_FINE_SYNC_1
                             : PLL_FINE_MEASURE_1;
      }
      interval_rearm(INTERVAL_ARM_CALIBRATE);
      break;
    case PLL_FINE_SYNC_1:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      pll.fine_state = PLL_FINE_SYNC_2;
      break;
    case PLL_FINE_SYNC_2:
      interval_next_reading(INTERVAL_ARM_CALIBRATE, NULL);
      pll.fine_state = PLL_FINE_MEASURE_1;
      break;
    case PLL_FINE_MEASURE_1:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      pll.fine_state = PLL_FINE_MEASURE_DELAY;
      pll.fine_retries = 0;
      fine_line_reset();
      break;
    case PLL_FINE_MEASURE_DELAY:
      if (pll.fine_index > READINGS) {
        interval_next_reading(INTERVAL_ARM_CALIBRATE, NULL);
        pll.fine_state = PLL_FINE_MEASURE_2;
        /* A loop over the readings that leaves after the first. */
        pll.fine_index = 1;
        if (absolute(fine_readings[0] - (1.0f * fine_y0 + fine_x0)) > BAD_TI) {
          task_dmessage("Bad TI in frequency measurement\r\n");
          pll.fine_state = PLL_FINE_MEASURE_1;
          pll.fine_retries++;
        }
      } else if (interval_next_reading(INTERVAL_ARM_CALIBRATE, &pll.fine_d) ==
                 0) {
        result = fine_retry("fine - Error with measurement 1\r\n");
        fine_line_reset();
      } else {
        fine_line_add();
        pll.fine_index++;
      }
      break;
    case PLL_FINE_MEASURE_2:
      interval_wait_reading();
      if (interval_reading.valid == 0) {
        result = fine_retry("fine - Error with measurement 2\r\n");
        if (result != PLL_STAGE_RESULT_FAILED) {
          pll.fine_state = PLL_FINE_MEASURE_1;
        }
        interval_rearm(INTERVAL_ARM_CALIBRATE);
      } else {
        result = fine_frequency();
        interval_rearm(INTERVAL_ARM_PLAIN);
      }
      break;
    case PLL_FINE_SLEW:
      interval_next_reading(INTERVAL_ARM_CALIBRATE, NULL);
      pll.fine_retries = 0;
      pll.fine_state = PLL_FINE_SLEW_MEASURE;
      break;
    case PLL_FINE_SLEW_MEASURE:
      interval_wait_reading();
      if (interval_reading.valid == 0) {
        result = fine_retry("fine-slew - Error with measurement\r\n");
      } else {
        result = fine_slew((float)interval_reading.value);
      }
      interval_rearm(INTERVAL_ARM_CALIBRATE);
      break;
    case PLL_FINE_FINE_SLEW:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      pll.fine_index--;
      if (pll.fine_index == 0) {
        result = PLL_STAGE_RESULT_DONE;
      }
      break;
    default:
      pll.fine_state = PLL_FINE_START;
      interval_next_reading(INTERVAL_ARM_CALIBRATE, NULL);
      pll.fine_retries = 0;
      pll.fine_state = PLL_FINE_SYNC_MEASURE;
      break;
  }
  if (result == PLL_STAGE_RESULT_FAILED) {
    pll.hold_causes |= HOLD_CAUSE_TI_ERROR;
  }
  return result;
}

/* Fills the EFC history back from its newest place over the entries
 * field_006 counts, on a line from that place's average toward the average
 * field_34e holds (0x455ca).  Nothing calls it, and nothing else refers to
 * either field; the 3543 keeps both, unused, without the routine. */
void aging_history_fill(void) {
  efc_ring* history = &pll.efc_history;
  float field_34e;
  float average = history->averages[history->stop_ptr];

  memcpy(&field_34e, &history->field_34e, sizeof field_34e);
  float step = (field_34e - average) /
               (float)((int32_t)(uint16_t)history->field_006 + 1);

  for (uint8_t index = history->stop_ptr;
       index != history->start_ptr && history->field_006 != 0;
       history->field_006--) {
    index = (index - 1) & HISTORY_INDEX_MASK;
    average += step;
    history->averages[index] = average;
  }
}

/* Reports the first satellite tracked, once. */
static void first_satellite_check(void) {
  uint8_t count;
  uint8_t pseudolite_count;

  if (first_satellite_logged != 0) {
    return;
  }
  uint16_t mask = set_interrupt_mask(CPU_INTERRUPT_LEVEL_1);

  if (!satellites_in_use(&count, &pseudolite_count, NULL, NULL)) {
    count = 0;
  }
  set_interrupt_mask(mask);
  if (count != 0) {
    status_happening(STATUS_FIRST_SATELLITE_SET);
    first_satellite_logged = 1;
  }
}

/* Has the GPS-UTC offset measured, power-up's last step. */
static void powerup_measure_offset(void) {
  pll.powerup_state = PLL_POWERUP_LEAP_SECONDS;
  pll.leap_ack_state = PLL_LEAP_ACK_START;
}

/* Power-up's fine step, and once it is done the clock's setting from GPS. */
static pll_stage_result powerup_fine(void) {
  static const float FINE_TFOM = 2e-06f;
  pll_stage_result result = fine();

  if (result == PLL_STAGE_RESULT_FAILED) {
    return PLL_STAGE_RESULT_FAILED;
  }
  if (result != PLL_STAGE_RESULT_DONE) {
    return PLL_STAGE_RESULT_RUNNING;
  }
  pll.tfom = FINE_TFOM;
  if (gps_reference_good != 0 && internal_pps_dead == 0) {
    clock_set(gps.status.time, oncore_date_pack(gps.status.date));
    status_happening(STATUS_DATE_TIME_VALID_SET);
    if (leap_second_near() != 0) {
      pll.powerup_countdown = CLOCK_CHECK_DELAY;
      pll.powerup_state = PLL_POWERUP_WAITING;
    } else {
      powerup_measure_offset();
    }
  }
  return PLL_STAGE_RESULT_RUNNING;
}

/* The power-up stage: waits for the ovens and for GPS, sets the frequency
 * coarsely and finely and the clock from GPS, then measures the GPS-UTC
 * offset; back to waiting for GPS once it is lost, but while the offset is
 * being measured (0x45a7a).  The 3543's has pllp_task measure the offset,
 * and logs the first satellite. */
pll_stage_result powerup(bool same_stage) {
  static const float COARSE_TFOM = 0.001f;
  pll_stage_result result = PLL_STAGE_RESULT_RUNNING;

  if (!same_stage || (int8_t)pll.powerup_state > PLL_POWERUP_LEAP_SECONDS) {
    memset(&pll.efc_history, 0, sizeof pll.efc_history);
    pll.aging_state = PLL_AGING_START;
    pll.efc_history.loop_settled = 0;
    first_satellite_logged = 0;
    pll.powerup_state = PLL_POWERUP_START;
  }
  switch (pll.powerup_state) {
    case PLL_POWERUP_INNER_OVEN:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      if (oven_warmed_up()) {
        pll.powerup_state = PLL_POWERUP_OUTER_OVEN;
        gpt_portgp |= OUTER_OVEN_ENABLE;
        outer_oven_enabled = 1;
      }
      break;
    case PLL_POWERUP_OUTER_OVEN:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      pll.powerup_state = PLL_POWERUP_WAITING_FOR_GPS;
      status_happening(STATUS_OVEN_WARMED_SET);
      break;
    case PLL_POWERUP_WAITING_FOR_GPS:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      pll.powerup_reference_lost = 0;
      if (gps_reference_good != 0 && internal_pps_dead == 0 &&
          (pll.hold_causes & HOLD_CAUSE_TEMPORARY_MODE) == HOLD_CAUSE_NONE &&
          (int8_t)pll.gps_init_state > PLL_GPS_INIT_HOLD_OFF_ACK) {
        pll.powerup_state = PLL_POWERUP_COARSE;
        pll.coarse_state = PLL_COARSE_SYNC;
      }
      break;
    case PLL_POWERUP_COARSE: {
      pll_stage_result coarse_result = coarse();

      if (coarse_result == PLL_STAGE_RESULT_DONE) {
        pll.tfom = COARSE_TFOM;
        pll.powerup_state = PLL_POWERUP_FINE;
        pll.fine_state = PLL_FINE_START;
      } else if (coarse_result == PLL_STAGE_RESULT_FAILED) {
        result = PLL_STAGE_RESULT_FAILED;
      }
      break;
    }
    case PLL_POWERUP_FINE:
      result = powerup_fine();
      break;
    case PLL_POWERUP_WAITING:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      pll.powerup_countdown--;
      if (pll.powerup_countdown == 0) {
        clock_check_against_gps();
        if (clock_gps_mismatch != 0) {
          pll.powerup_countdown = CLOCK_RECHECK_DELAY;
        } else {
          powerup_measure_offset();
        }
      }
      break;
    case PLL_POWERUP_LEAP_SECONDS:
      interval_next_reading(INTERVAL_ARM_PLAIN, NULL);
      if ((int8_t)pll.gps_init_state > PLL_GPS_INIT_HOLD_OFF_ACK &&
          gps_leap_ack(&pll.leap_ack_state) == PLL_STAGE_RESULT_DONE) {
        result = PLL_STAGE_RESULT_DONE;
      }
      break;
    default:
      interval_rearm(INTERVAL_ARM_PLAIN);
      pll.powerup_state = PLL_POWERUP_INNER_OVEN;
      break;
  }
  first_satellite_check();
  if ((int8_t)pll.powerup_state > PLL_POWERUP_WAITING_FOR_GPS &&
      (gps_reference_good == 0 || internal_pps_dead != 0 ||
       (pll.hold_causes & HOLD_CAUSE_TEMPORARY_MODE) != HOLD_CAUSE_NONE)) {
    pll.powerup_reference_lost = 1;
  }
  if (pll.powerup_reference_lost != 0 &&
      (pll.powerup_state != PLL_POWERUP_LEAP_SECONDS || !leap_ack_busy())) {
    pll.powerup_state = PLL_POWERUP_WAITING_FOR_GPS;
    result = PLL_STAGE_RESULT_RUNNING;
  }
  return result;
}

/* The log's event for a holdover, by its first hold cause in the image's
 * order. */
static log_event_code holdover_event(void) {
  static const struct {
    pll_hold_cause cause;
    log_event_code event;
  } EVENTS[] = {
      {HOLD_CAUSE_MANUAL, LOG_HOLDOVER_MANUAL},
      {HOLD_CAUSE_GPS, LOG_HOLDOVER_GPS},
      {HOLD_CAUSE_TI_ERROR, LOG_HOLDOVER_TI_ERROR},
      {HOLD_CAUSE_TI_LIMIT_EXCEEDED, LOG_HOLDOVER_TI_LIMIT},
      {HOLD_CAUSE_TEMPORARY_MODE, LOG_HOLDOVER_TEMPORARY},
      {HOLD_CAUSE_HARDWARE_FAILURE, LOG_HOLDOVER_HW_ERROR},
      {HOLD_CAUSE_1PPS_SELECTION, LOG_HOLDOVER_SELECTING_PPS},
  };

  for (size_t i = 0; i < sizeof EVENTS / sizeof EVENTS[0]; i++) {
    if ((pll.hold_causes & EVENTS[i].cause) != HOLD_CAUSE_NONE) {
      return EVENTS[i].event;
    }
  }
  return LOG_HOLDOVER_STARTED;
}

/* Sets the GPS lock and holdover lamps' flags and the status they imply for
 * the stage just entered; locking and a new holdover are logged (0x4606c). */
void pll_stage_status(void) {
  switch (pll.stage) {
    case PLL_STAGE_POWERUP:
    case PLL_STAGE_POWERUP_RECOVERY:
    case PLL_STAGE_HOLDOVER:
    case PLL_STAGE_HOLDOVER_RECOVERY:
    case PLL_STAGE_DIAG:
    case PLL_STAGE_FATAL_ERROR:
      if (pll.led_gps_lock != 0) {
        pll.led_gps_lock = 0;
        status_happening(STATUS_LOCKED_CLEARED);
      }
      interval_mean_flag = 0;
      break;
    case PLL_STAGE_STARTUP_PLL:
    case PLL_STAGE_NORMAL_PLL:
      if (pll.led_gps_lock == 0) {
        pll.led_gps_lock = 1;
        log_event(LOG_GPS_LOCK_STARTED);
        status_happening(STATUS_LOCKED_SET);
      }
      holdover_duration_exceeded = 0;
      pwma_force_level(0);
      status_happening(STATUS_HOLDOVER_THRESHOLD_CLEARED);
      pll.leap_check_requested = 1;
      break;
    default:
      break;
  }
  switch (pll.stage) {
    case PLL_STAGE_POWERUP:
    case PLL_STAGE_POWERUP_RECOVERY:
    case PLL_STAGE_STARTUP_PLL:
    case PLL_STAGE_NORMAL_PLL:
    case PLL_STAGE_DIAG:
    case PLL_STAGE_FATAL_ERROR:
      pll.led_holdover = 0;
      break;
    case PLL_STAGE_HOLDOVER:
      if (pll.led_holdover == 0) {
        log_event(holdover_event());
        pll.led_holdover = 1;
      }
      status_happening(pll.manual == 0 ? STATUS_WAITING_SET
                                       : STATUS_HOLDING_SET);
      break;
    case PLL_STAGE_HOLDOVER_RECOVERY:
      if (pll.led_holdover == 0) {
        pll.led_holdover = 1;
      }
      status_happening(STATUS_RECOVERING_SET);
      break;
    default:
      break;
  }
}

/* Sends @@Aw, the engine's time mode; whether it was sent. */
static bool time_mode_send(int32_t mode) {
  int32_t arguments[4];

  arguments[0] = mode;
  return gpsx_send(GPS_REQUEST_UTC_SELECT, GPS_ARGUMENTS_SET, arguments,
                   GPS_ACK_STAGE) != 0;
}

/* The GPS-UTC offset, from the engine's time in the other mode less the
 * clock's, to 16 bits, as the engine's mode says. */
static int16_t utc_offset_measured(void) {
  enum { SECONDS_PER_DAY = 86400 };
  uint32_t date;
  time_of_day time;

  get_gps_datetime(&date, &time);
  int32_t days = date_to_mjd(gps.status.date) - date_to_days(date);
  int32_t offset = hms_to_seconds(gps.status.time) - time_to_seconds(time);

  offset += days * SECONDS_PER_DAY;
  return gps.utc_time == ONCORE_TIME_UTC ? -offset : offset;
}

/* Steps the measuring of the GPS-UTC offset: sets the engine's time mode if
 * it is not the setting's, switches it with @@Aw, takes the offset as soon
 * as that is acknowledged and switches it back; done when that is
 * acknowledged (0x46a38).  The 3543's asks for a @@Ba after the switch and
 * waits for it; this one compares the last @@Ba, whichever mode it was in. */
pll_stage_result gps_leap_ack(pll_leap_ack_state* state) {
  if (*state == PLL_LEAP_ACK_START || (int8_t)*state > PLL_LEAP_ACK_BACK_ACK) {
    bool mode_set =
        (gps.utc_time == ONCORE_TIME_UTC && nv_settings.gps_utc != 0) ||
        (gps.utc_time == ONCORE_TIME_GPS && nv_settings.gps_utc == 0);

    *state = mode_set ? PLL_LEAP_ACK_SWITCH_SEND : PLL_LEAP_ACK_MODE_SEND;
  }
  switch (*state) {
    case PLL_LEAP_ACK_MODE_SEND:
      if (time_mode_send((int8_t)nv_settings.gps_utc)) {
        *state = PLL_LEAP_ACK_MODE_ACK;
      }
      return PLL_STAGE_RESULT_RUNNING;
    case PLL_LEAP_ACK_MODE_ACK:
      if (gps_ack_received() == 0) {
        return PLL_STAGE_RESULT_RUNNING;
      }
      if (gps_ack_code == ACK_OK) {
        *state = PLL_LEAP_ACK_SWITCH_SEND;
        return PLL_STAGE_RESULT_RUNNING;
      }
      *state = PLL_LEAP_ACK_MODE_SEND;
      break;
    case PLL_LEAP_ACK_SWITCH_SEND:
      if (time_mode_send(gps.utc_time == ONCORE_TIME_GPS)) {
        *state = PLL_LEAP_ACK_SWITCH_ACK;
      }
      return PLL_STAGE_RESULT_RUNNING;
    case PLL_LEAP_ACK_SWITCH_ACK:
      if (gps_ack_received() == 0) {
        return PLL_STAGE_RESULT_RUNNING;
      }
      if (gps_ack_code == ACK_OK) {
        set_gps_utc_offset(utc_offset_measured());
        *state = PLL_LEAP_ACK_BACK_SEND;
        return PLL_STAGE_RESULT_RUNNING;
      }
      *state = PLL_LEAP_ACK_START;
      break;
    case PLL_LEAP_ACK_BACK_SEND:
      if (time_mode_send(gps.utc_time == ONCORE_TIME_GPS)) {
        *state = PLL_LEAP_ACK_BACK_ACK;
      }
      return PLL_STAGE_RESULT_RUNNING;
    case PLL_LEAP_ACK_BACK_ACK:
      if (gps_ack_received() == 0) {
        return PLL_STAGE_RESULT_RUNNING;
      }
      if (gps_ack_code == ACK_OK) {
        *state = PLL_LEAP_ACK_DONE;
        return PLL_STAGE_RESULT_DONE;
      }
      *state = PLL_LEAP_ACK_BACK_SEND;
      break;
    default:
      *state = PLL_LEAP_ACK_START;
      return PLL_STAGE_RESULT_RUNNING;
  }
  task_dmessage("Error in leapsecond ack\r\n");
  return PLL_STAGE_RESULT_RUNNING;
}

/* Gives up an awaited acknowledgment: one in is no longer awaited, one
 * still to come is dropped when it comes. */
static void ack_abandon(void) {
  if (gps_ack_ready == 0) {
    gps_ack_abandoned = 1;
  } else {
    gps_ack_awaited = GPS_ACK_NONE;
  }
}

/* An acknowledgment has come or timed out: an abandoned one is dropped, a
 * console command's is no longer awaited. */
static void ack_done(void) {
  if (gps_ack_abandoned != 0) {
    gps_ack_awaited = GPS_ACK_NONE;
    gps_ack_abandoned = 0;
  } else if (gps_ack_awaited == GPS_ACK_COMMAND) {
    gps_ack_awaited = GPS_ACK_NONE;
    task_dmessage("GPS command completed\r\n");
  }
}

/* Takes a reply from plla_exchange, if one waits. */
static void reply_take(void) {
  gps_request_entry reply;

  if ((uint8_t)psos_request_x(plla_exchange, &reply, 1, 0) != 0) {
    return;
  }
  if (reply.result != GPS_RESULT_SUCCESS) {
    plla_failed_count++;
  }
  if (reply.sender == GPS_SENDER_SEQUENCE) {
    if (gps_ack_awaited == GPS_ACK_NONE) {
      plla_unexpected_count++;
    }
    gps_ack_code = reply.result;
    gps_ack_ready = 1;
    gps_ack_wait_count = 0;
    ack_done();
  } else if (reply.sender == GPS_SENDER_SETTING) {
    pll_scpi_complete(&plla_unexpected_count);
  } else {
    plla_unknown_count++;
  }
  plla_received_count++;
}

/* Counts a second of an awaited acknowledgment: one in is no longer awaited
 * after 10, one not in times out after 1200. */
static void ack_wait(void) {
  enum { READY_SECONDS = 10, TIMEOUT_SECONDS = 1200 };

  if (gps_ack_awaited == GPS_ACK_NONE) {
    return;
  }
  gps_ack_wait_count++;
  if (gps_ack_wait_count > READY_SECONDS && gps_ack_ready != 0) {
    gps_ack_awaited = GPS_ACK_NONE;
  } else if (gps_ack_wait_count > TIMEOUT_SECONDS) {
    gps_ack_code = ACK_TIMED_OUT;
    gps_ack_ready = 1;
    gps_ack_wait_count = 0;
    task_dmessage("GPS acknowledgment timed out\r\n");
    ack_done();
  }
}

/* Reports the GPS reference's coming and going. */
static void reference_check(void) {
  bool good = gps.reference_qualified != 0 && gps_pps_dead == 0;

  if (good && gps_reference_good == 0) {
    gps_reference_good = 1;
    status_happening(STATUS_SATELLITES_SUFFICIENT_SET);
  } else if (!good && gps_reference_good != 0) {
    gps_reference_good = 0;
    status_happening(STATUS_SATELLITES_SUFFICIENT_CLEARED);
  }
}

/* A stage's message as it is entered. */
static void stage_entered(bool same_stage, const char* message) {
  if (!same_stage) {
    pll_stage_status();
    task_dmessage(message);
  }
}

/* Steps the stage a second. */
static void stage_step(bool same_stage) {
  enum { IDLE_TICKS = 0x400 };
  pll_stage_result result;

  switch (pll.stage) {
    case PLL_STAGE_POWERUP:
      if (!same_stage) {
        pll_lock = 0;
      }
      stage_entered(same_stage, "PLL powerup\r\n");
      result = powerup(same_stage);
      if (result == PLL_STAGE_RESULT_DONE) {
        pll.stage = PLL_STAGE_STARTUP_PLL;
      } else if (result == PLL_STAGE_RESULT_FAILED) {
        pll_restart();
      }
      return;
    case PLL_STAGE_POWERUP_RECOVERY:
      stage_entered(same_stage, "Went into powerup recovery\r\n");
      if (!same_stage) {
        leap_recheck_requested = 1;
      }
      result = pll_reference_check(same_stage);
      if (result == PLL_STAGE_RESULT_DONE) {
        pll.stage = PLL_STAGE_HOLDOVER_RECOVERY;
      } else if (result == PLL_STAGE_RESULT_FAILED) {
        enter_holdover();
      }
      return;
    case PLL_STAGE_HOLDOVER:
      stage_entered(same_stage, "Went into holdover\r\n");
      if (holdover(same_stage) == PLL_STAGE_RESULT_DONE) {
        pll.stage = PLL_STAGE_HOLDOVER_RECOVERY;
      }
      return;
    case PLL_STAGE_HOLDOVER_RECOVERY:
      if (!same_stage) {
        pll_lock = 1;
      }
      stage_entered(same_stage, "Went into holdover recovery\r\n");
      result = holdover_recovery(same_stage);
      if (result == PLL_STAGE_RESULT_DONE) {
        pll.stage = pll.recovery_state == PLL_RECOVERY_DIRECT
                        ? PLL_STAGE_NORMAL_PLL
                        : PLL_STAGE_STARTUP_PLL;
      } else if (result == PLL_STAGE_RESULT_FAILED) {
        enter_holdover();
      }
      return;
    case PLL_STAGE_STARTUP_PLL:
      if (!same_stage) {
        pll_lock = 1;
      }
      stage_entered(same_stage, "Went into PLL startup\r\n");
      result = startup_pll(same_stage);
      if (result == PLL_STAGE_RESULT_DONE) {
        pll.stage = PLL_STAGE_NORMAL_PLL;
      } else if (result == PLL_STAGE_RESULT_FAILED) {
        enter_holdover();
      }
      return;
    case PLL_STAGE_NORMAL_PLL:
      stage_entered(same_stage, "Went into PLL normal\r\n");
      if (pll_normal(same_stage) == PLL_STAGE_RESULT_FAILED) {
        enter_holdover();
      }
      return;
    case PLL_STAGE_DIAG:
      if (!same_stage) {
        pll_stage_status();
        pll.loop_running = 0;
        task_dmessage("Went into Diag\r\n");
      }
      if (gps_diag_sequence(same_stage)) {
        pll_restart();
      }
      return;
    case PLL_STAGE_IDLE:
      stage_entered(same_stage, "Went into Idle\r\n");
      break;
    case PLL_STAGE_FATAL_ERROR:
      stage_entered(same_stage, "Went into fatal error\r\n");
      break;
    default:
      pll.stage = PLL_STAGE_POWERUP;
      break;
  }
  psos_pause(IDLE_TICKS);
}

/* The pllp task: sets the loop up, from power-up or after a reboot as
 * power-up recovery, then each second steps its stage, takes the GPS's
 * acknowledgments, steps the GPS sequences and the settings server and
 * keeps the GPS's and the loop's state in the preserved region
 * (0x4709c).  It enables input capture 2's interrupt, which the 3543's
 * does not. */
void pllp_task(void) {
  /* The EFC's gain, fractional frequency a count. */
  static const float EFC_GAIN = 6.25e-13f;
  bool system_preset = false;
  pll_stage last_stage = PLL_STAGE_INVALID;

  watchdog_pll++;
  interval_tick_wait = 0;
  pll_unread_flag_1 = 0;
  pll_unread_flag_2 = 0;
  pll_restart_requested = 0;
  gps_ack_wait_count = 0;
  gps_ack_code = 1;
  pll_scpi_reply_pending = 0;
  pll_scpi_signal_delay = 0;
  gps_ack_ready = 0;
  gps_ack_awaited = GPS_ACK_NONE;
  gps_ack_abandoned = 0;
  douglas_start_requested = 0;
  douglas_stop_requested = 0;
  douglas_finish_requested = 0;
  douglas_finish_nv_argument = REQUEST_SOURCE_INTERNAL;
  selftest_requested = 0;
  clock_change_applied = 0;
  clock_change_armed = 0;
  pll_debug_enabled = 0;
  restart_reference_seconds = pll.reference_seconds;
  restart_reference_uptime = pll.reference_uptime;
  interval_mean_flag = 0;
  clock_gps_mismatch = 0;
  efc_gain_set(EFC_GAIN);
  if (pll.stage == PLL_STAGE_INVALID) {
    pll.stage = PLL_STAGE_POWERUP;
    system_preset = preserved_region.restore != PRESERVED_REGION_RESTORE;
    if (system_preset) {
      log_event(LOG_SYSTEM_PRESET);
    } else {
      status_happening(STATUS_POWER_ON);
      log_event(LOG_POWER_ON);
    }
    if (nv_settings.douglas_state_powerup != 0) {
      nv_settings.douglas_state = 0;
    }
  } else {
    pll.previous_stage = pll.stage;
    if (pll.stage != PLL_STAGE_POWERUP) {
      pll.stage = PLL_STAGE_POWERUP_RECOVERY;
    }
    log_event(LOG_REBOOT);
  }
  ti_setpoint = 0.0f;
  counter_init();
  pllp_start_nothing_a();
  pllp_start_nothing_b();
  gpsx_sent_count = 0;
  plla_received_count = 0;
  plla_unexpected_count = 0;
  plla_unknown_count = 0;
  plla_failed_count = 0;
  watchdog_pll++;
  if (pll.stage == PLL_STAGE_POWERUP) {
    counter_reset();
    selftest_print_failure(system_preset);
  }
  pll_stage_status();
  input_capture_2_enable();
  pll.loop_running = 1;
  for (;;) {
    if (pll_restart_requested != 0) {
      pll_restart();
      last_stage = PLL_STAGE_INVALID;
      pll_restart_requested = 0;
    }
    if (selftest_requested != 0) {
      pll.stage = PLL_STAGE_DIAG;
    }
    bool same_stage = pll.stage == last_stage;

    if (!same_stage) {
      last_stage = pll.stage;
      if (gps_ack_awaited == GPS_ACK_STAGE) {
        ack_abandon();
      }
      pll.sync_requested = 0;
      clock_gps_mismatch = 0;
    }
    reference_check();
    stage_step(same_stage);
    pll.reference_seconds = fpga_read_seconds();
    pll.reference_uptime = get_uptime();
    watchdog_pll++;
    if (clock_change_applied != 0) {
      nv_save(REQUEST_SOURCE_INTERNAL);
      clock_change_applied = 0;
      clock_change_armed = 0;
    }
    reply_take();
    ack_wait();
    gps_init_sequence();
    gps_leap_sequence();
    if (gps_command.code != GPS_CONSOLE_NONE &&
        gps_ack_awaited == GPS_ACK_NONE) {
      gps_command_send();
    }
    pll_scpi_receive();
    memcpy(preserved_region.values, retained_block, sizeof retained_block);
    preserved_region.gps = gps;
    preserved_region.pll = pll;
    preserved_region.restore = PRESERVED_REGION_RESTORE;
    preserved_region.checksum =
        record_checksum(&preserved_region, sizeof preserved_region);
    leds_update();
  }
}
