/* The numeric SCPI descriptors' validators and step routines, which
 * pllc's validate_num calls through a descriptor
 * (docs/firmware/structures.md, "Numeric SCPI parameters"): the clamps
 * to a value's limits and steps, the step loads, and the report of a
 * clamped value, written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"; docs/firmware/modules.md,
 * `applications/scpi/validators`).  The exported C includes this file
 * after its own, so the types and prototypes it declares are in scope;
 * each function here keeps its generated prototype. */

/* round_float_to_step and clamp_double_to_step_and_limits: beyond so
 * many steps the step is a thousand times coarser; a value rounds half
 * away from zero. */
static const double PLLC_COARSE_STEPS = 1e9;

static const float PLLC_COARSER = 1000.0f;

static const double PLLC_HALF = 0.5;

/* Prints that a value was clamped to its minimum (0) or maximum, and
 * reports it out of range. */
void report_clamped(bool too_large, request_source source) {
  if (too_large) {
    task_dmessage("Value too large, set to max limit\r\n");
  } else {
    task_dmessage("Value too small, set to min limit\r\n");
  }
  status_report_from(STATUS_DATA_OUT_OF_RANGE, source);
}

/* A float clamped to its minimum and maximum into *clamped, reporting a
 * clamp: 1 if it clamped. */
uint32_t clamp_float(float* value, float* clamped, float* minimum,
                     float* maximum, request_source source) {
  if (float_compare(*minimum, *value) > 0) {
    report_clamped(false, source);
    *clamped = *minimum;
    return 1;
  }
  if (float_compare(*value, *maximum) > 0) {
    report_clamped(true, source);
    *clamped = *maximum;
    return 1;
  }
  *clamped = *value;
  return 0;
}

/* A float's whole steps, rounded half away from zero, the step a
 * thousand times coarser beyond 1e9 steps, as round_float_to_step and
 * clamp_float_to_step_double both reckon them; the step used. */
static double scpi_validators_whole_steps(float value, float* step) {
  double rounded = float_to_double(value);
  double whole;

  float steps = double_to_float(
      double_divide_reversed_pointer(float_to_double(*step), &rounded));
  if (double_compare(float_to_double(steps), PLLC_COARSE_STEPS) < 0 ||
      double_compare(float_to_double(steps), -PLLC_COARSE_STEPS) > 0) {
    *step = float_multiply(*step, PLLC_COARSER);
  }
  float half;

  if (double_compare(0.0, rounded) >= 0) {
    half = PLLC_HALF;
  } else {
    half = -PLLC_HALF;
  }
  double_add_in_place(&rounded, float_to_double(float_multiply(half, *step)));
  double_divide_in_place(&rounded, float_to_double(*step));
  rounded = modf(rounded, &whole);
  return whole;
}

/* A float rounded to the nearest multiple of its step. */
float round_float_to_step(float* value, float* step_pointer) {
  float step = *step_pointer;
  double whole = scpi_validators_whole_steps(*value, &step);

  double_multiply_in_place(&whole, float_to_double(step));
  return double_to_float(whole);
}

/* A float step record's routine, which returns the step. */
typedef float scpi_validators_float_step(scpi_step* step, float* value,
                                         int32_t index);

/* A float clamped to its minimum and maximum, then rounded to its step. */
float clamp_float_to_step_and_limits(float* value, int32_t index,
                                     float* minimum, float* maximum,
                                     scpi_step* step, int32_t source) {
  float clamped;

  clamp_float(value, &clamped, minimum, maximum, source);
  float step_size =
      ((scpi_validators_float_step*)step->function)(step, &clamped, index);
  clamped = round_float_to_step(&clamped, &step_size);
  return clamped;
}

/* A float clamped to its minimum and maximum, then divided by its step
 * and rounded: the steps, as an int. */
int32_t clamp_float_to_step_double(float* value, int32_t index, float* minimum,
                                   float* maximum, scpi_step* step,
                                   int32_t source) {
  float clamped;

  clamp_float(value, &clamped, minimum, maximum, source);
  float step_size =
      ((scpi_validators_float_step*)step->function)(step, &clamped, index);
  return double_to_integer(scpi_validators_whole_steps(clamped, &step_size));
}

/* A long rounded toward zero to its step, then clamped to its minimum and
 * maximum, reporting a clamp. */
int32_t clamp_to_limits(int32_t* value, int32_t index, int32_t* minimum,
                        int32_t* maximum, scpi_step* step, int32_t source) {
  int32_t step_size = step->function(step, value, index);

  if (step_size != 1) {
    *value = step_size * (*value / step_size);
  }
  if (*value > *maximum) {
    report_clamped(true, source);
    return *maximum;
  }
  if (*value < *minimum) {
    report_clamped(false, source);
    return *minimum;
  }
  return *value;
}

/* An unsigned long rounded toward zero to its step, then clamped to its
 * minimum and maximum, reporting a clamp. */
uint32_t clamp_to_step_and_limits(uint32_t* value, int32_t index,
                                  uint32_t* minimum, uint32_t* maximum,
                                  scpi_step* step, int32_t source) {
  uint32_t step_size = step->function(step, value, index);

  if (step_size != 1) {
    *value = step_size * (*value / step_size);
  }
  if (*value > *maximum) {
    report_clamped(true, source);
    return *maximum;
  }
  if (*value < *minimum) {
    report_clamped(false, source);
    return *minimum;
  }
  return *value;
}

/* A long's bits within its mask, the descriptor's step slot. */
uint32_t mask_to_limits(uint32_t* value, int32_t index, uint32_t* minimum,
                        uint32_t* maximum, uint32_t* mask, int32_t source) {
  return *mask & *value;
}

/* The larger of two floats. */
float float_max_of(float* a, float* b) {
  return float_compare(*a, *b) > 0 ? *a : *b;
}

/* The smaller of two floats. */
float float_min_of(float* a, float* b) {
  return float_compare(*b, *a) > 0 ? *a : *b;
}

/* A double clamped to its minimum and maximum into *clamped, reporting a
 * clamp: 1 if it clamped. */
uint32_t clamp_double(double* value, double* clamped, double* minimum,
                      double* maximum, request_source source) {
  if (double_compare(*value, *minimum) > 0) {
    report_clamped(false, source);
    *clamped = *minimum;
    return 1;
  }
  if (double_compare(*maximum, *value) > 0) {
    report_clamped(true, source);
    *clamped = *maximum;
    return 1;
  }
  *clamped = *value;
  return 0;
}

/* A double's whole steps as an int, as scpi_validators_whole_steps
 * reckons a float's. */
static int32_t scpi_validators_double_steps(double value, double step) {
  double half;
  double whole;
  const double steps = double_divide_reversed_pointers(&step, &value);

  if (double_compare(PLLC_COARSE_STEPS, steps) > 0 ||
      double_compare(-PLLC_COARSE_STEPS, steps) < 0) {
    double_multiply_in_place(&step, PLLC_COARSER);
  }
  if (double_compare(0.0, value) >= 0) {
    half = PLLC_HALF;
  } else {
    half = -PLLC_HALF;
  }
  double_add_in_place(&value, double_multiply_pointers(&half, &step));
  double_divide_in_place(&value, step);
  value = modf(value, &whole);
  return double_to_integer(whole);
}

/* A double clamped to its minimum and maximum, then divided by its step
 * and rounded half away from zero, the step a thousand times coarser
 * beyond 1e9 steps: the steps, as an int. */
int32_t clamp_double_to_step_and_limits(double* value, uint32_t index,
                                        double* minimum, double* maximum,
                                        scpi_double_step* step_record,
                                        int32_t source) {
  double clamped;

  clamp_double(value, &clamped, minimum, maximum, source);
  double step = step_record->function(step_record, &clamped, index);

  return scpi_validators_double_steps(clamped, step);
}

/* A double clamped to its minimum and maximum. */
double clamp_double_to_limits(double* value, int32_t index, double* minimum,
                              double* maximum, scpi_double_step* step,
                              int32_t source) {
  double clamped;

  clamp_double(value, &clamped, minimum, maximum, source);
  return clamped;
}

/* A double step record's own step, the step of the double descriptors. */
double load_double(scpi_double_step* step, double* value, int32_t index) {
  return step->value;
}

/* A step record's own step, the position setters' unit step; load_long's
 * code again. */
int32_t load_long_unit_step(scpi_step* step, void* value, int32_t index) {
  return step->value;
}

/* A step record's own step, the step of most integer descriptors. */
int32_t load_long(scpi_step* step, void* value, int32_t index) {
  return step->value;
}

/* A double step record's own step, load_double's code again; some of
 * the double step descriptors point at it. */
double load_double_param(scpi_double_step* step, double* value, int32_t index) {
  return step->value;
}
