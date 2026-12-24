/* The 58501A prototype's clamps, 0x16b74 to 0x17158: each says a value
 * was out of its bounds where clamps_reported is set, which nothing in the
 * image sets; six of them, which no production image has and nothing here
 * calls, take the bounds by value. */
#include "firmware.h"

/* A step a number is rounded to: its size, and how it is had. */
typedef struct __attribute__((packed)) clamp_step {
  float size;
  float (*size_of)(struct clamp_step* step, void* value, int32_t index);
} clamp_step;

extern uint8_t clamps_reported;

/* 0x16b74 */
void report_clamped(uint8_t high) {
  task_dmessage(high != 0 ? "Value too large, set to max limit\r\n"
                          : "Value too small, set to min limit\r\n");
}

static void report(uint8_t wanted, uint8_t high) {
  if (wanted != 0 && clamps_reported != 0) {
    report_clamped(high);
  }
}

/* 0x16c04: whether the value was out of bounds. */
uint32_t clamp_float(float* value, float* clamped, float* minimum,
                     float* maximum, uint8_t reported) {
  if (*minimum > *value) {
    report(reported, 0);
    *clamped = *minimum;
    return 1;
  }
  if (*value > *maximum) {
    report(reported, 1);
    *clamped = *maximum;
    return 1;
  }
  *clamped = *value;
  return 0;
}

/* 0x16c80 */
uint32_t clamp_double(double* value, double* clamped, double* minimum,
                      double* maximum, uint8_t reported) {
  if (*minimum > *value) {
    report(reported, 0);
    *clamped = *minimum;
    return 1;
  }
  if (*value > *maximum) {
    report(reported, 1);
    *clamped = *maximum;
    return 1;
  }
  *clamped = *value;
  return 0;
}

/* 0x16e4c: a whole number, cut to a multiple of its step, then clamped. */
int32_t clamp_to_limits(int32_t* value, int32_t index, int32_t* minimum,
                        int32_t* maximum, clamp_step* step, int32_t source) {
  int32_t size = step->size_of(step, value, index);
  if ((double)size != 1.0) {
    *value = *value / size * size;
  }
  if (*value > *maximum) {
    report(1, 1);
    return *maximum;
  }
  if (*minimum > *value) {
    report(1, 0);
    return *minimum;
  }
  return *value;
}

/* 0x16fb0 */
void clamp_float_between(float* value, float low, float high) {
  float clamped;
  clamp_float(value, &clamped, &low, &high, 0);
  if (*value != clamped) {
    *value = clamped;
  }
}

/* 0x16fec */
void clamp_float_above(float* value, float low) {
  float high = *value;
  float clamped;
  clamp_float(value, &clamped, &low, &high, 0);
  if (*value != clamped) {
    *value = clamped;
  }
}

/* 0x1702c */
void clamp_float_below(float* value, float high) {
  float low = *value;
  float clamped;
  clamp_float(value, &clamped, &low, &high, 0);
  if (*value != clamped) {
    *value = clamped;
  }
}

/* 0x1706c */
void clamp_double_between(double* value, double low, double high) {
  double clamped;
  clamp_double(value, &clamped, &low, &high, 0);
  if (clamped != *value) {
    *value = clamped;
  }
}

/* 0x170b4 */
void clamp_double_above(double* value, double low) {
  double high = *value;
  double clamped;
  clamp_double(value, &clamped, &low, &high, 0);
  if (clamped != *value) {
    *value = clamped;
  }
}

/* 0x17106 */
void clamp_double_below(double* value, double high) {
  double low = *value;
  double clamped;
  clamp_double(value, &clamped, &low, &high, 0);
  if (clamped != *value) {
    *value = clamped;
  }
}
