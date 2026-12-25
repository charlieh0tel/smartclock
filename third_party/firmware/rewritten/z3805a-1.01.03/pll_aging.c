/* From the 58503B 1.01.04's rewritten/pll_aging.c and the Z3815A 4010's
 * rewritten/pll_aging.c, the Z3805A 1.01.03's own beside common/'s: of its
 * functions, those the Z3805A 1.01.03's code carries identical or
 * relocated (docs/records/firmware-z3805a-1.01.03-waves.md, "The link list").
 * Its comments' addresses are the Z3805A 1.01.03's, but where they name another
 * image.  Each keeps its generated prototype. */

static const float PLL_AGING_SAMPLES_FLOAT = 2700.0f;

static const double PLL_AGING_SAMPLES_DOUBLE = 2700.0;

/* An entry's time over this is in days (32 entries of 2700 s a day). */
static const float PLL_AGING_ENTRIES_PER_DAY = 32.0f;

/* The HQ, the predicted holdover uncertainty, before there is a fit
 * (efc_history_update, 0x41a68) and of a constant fit (aging_fit,
 * 0x420a4). */
static const float PLL_AGING_UNFITTED_UNCERTAINTY = 0.000432f;

/* An entry's weight: of a partial sum or the first hours, of most of
 * its samples, of them all; 0 is an empty entry. */
static const uint8_t PLL_AGING_WEIGHT_PARTIAL = 1;

static const uint8_t PLL_AGING_WEIGHT_MOST = 2;

/* An entry's residual from the curve, a + b t + c w. */
static float pll_aging_residual(aging_curve_state* curve, uint32_t entry) {
  float line = float_add(float_multiply(curve->b, pll.efc_history.times[entry]),
                         curve->a);
  float curve_value =
      float_add(line, float_multiply(curve->c, pll.efc_history.logs[entry]));

  return float_subtract_reversed(curve_value, pll.efc_history.averages[entry]);
}

/* The HQ's rate: the noise of the residuals' successive differences
 * times scale, over 1e-11, over the EFC's counts per unit fractional
 * frequency. */
static double pll_aging_rate(int32_t steps, float variation, double scale) {
  static const float HALF_DEGREE = -0.5f;
  static const double UNIT = 1e-11;
  double noise = sqrt(float_to_double(float_divide_reversed(
      float_add(integer_to_float(steps), HALF_DEGREE), variation)));
  double scaled = double_divide_reversed(UNIT, double_multiply(noise, scale));

  return double_divide_reversed(float_to_double(efc_gains.reciprocal_fine),
                                scaled);
}

/* Fits whichever of a line and a log curve fits better, the log curve
 * when its rms is under three quarters of the line's or fewer than 16
 * entries are well weighted. */
static uint32_t pll_aging_fit_best(uint8_t minimum_weight,
                                   int32_t well_weighted) {
  static const float LINE_ADVANTAGE = 0.75f;
  static const int32_t ENOUGH_FOR_LINE = 16;
  aging_curve_state candidate;

  aging_curve.minimum_weight = minimum_weight;
  candidate.minimum_weight = minimum_weight;
  uint32_t failed = fit_linear(&aging_curve);

  failed |= fit_logarithmic(&candidate);
  aging_curve.mode = AGING_FIT_LINE;
  if (float_compare(float_multiply(aging_curve.rms, LINE_ADVANTAGE),
                    candidate.rms) > 0 ||
      well_weighted < ENOUGH_FOR_LINE) {
    aging_curve.a = candidate.a;
    aging_curve.b = candidate.b;
    aging_curve.c = candidate.c;
    aging_curve.rms = candidate.rms;
    aging_curve.mode = AGING_FIT_LOG;
  }
  fit_quality(&aging_curve);
  return failed;
}

/* The means, Sxx, Sxy and Syy of the entries of the record's weight or
 * more, and from them the line, or with_slope 0 the mean, and its rms;
 * PLL_AGING_FIT_FAILED and zeros with two entries or fewer, or with
 * all their x the same. */
int32_t linear_regression(regression_record* record, int32_t with_slope) {
  static const double FEWEST = 2.0;
  static const float TWO = 2.0f;
  float x_sum = 0.0f;
  float y_sum = 0.0f;
  float x_mean = 0.0f;
  float y_mean = 0.0f;
  float sxx = 0.0f;
  float sxy = 0.0f;
  float syy = 0.0f;
  uint16_t count = 0;

  for (int32_t i = 0; i < PLL_AGING_ENTRIES; i++) {
    if (record->weights[i] >= record->minimum_weight) {
      float_add_in_place(&x_sum, record->x[i]);
      float_add_in_place(&y_sum, record->y[i]);
      count++;
    }
  }
  if (count != 0) {
    x_mean = float_divide_reversed(unsigned_to_float(count), x_sum);
    y_mean = float_divide_reversed(unsigned_to_float(count), y_sum);
  }
  for (int32_t i = 0; i < PLL_AGING_ENTRIES; i++) {
    if (record->weights[i] >= record->minimum_weight) {
      float dx = float_subtract(record->x[i], x_mean);
      float dy = float_subtract(record->y[i], y_mean);

      sxx = float_add(sxx, float_multiply(dx, dx));
      float_add_in_place(&sxy, float_multiply(dx, dy));
      float_add_in_place(&syy, float_multiply(dy, dy));
    }
  }
  if (double_compare(FEWEST, unsigned_to_double(count)) <= 0 ||
      pll_is_zero(sxx)) {
    record->slope = 0.0f;
    record->rms = 0.0f;
    record->intercept = 0.0f;
    return PLL_AGING_FIT_FAILED;
  }
  float degrees_of_freedom = integer_to_float(count - 2);

  if (with_slope == 0) {
    record->rms = pll_aging_root_mean(syy, degrees_of_freedom);
    record->intercept = y_mean;
    record->slope = 0.0f;
  } else {
    float slope = float_divide(sxy, sxx);

    record->slope = slope;
    float explained =
        float_add(float_multiply(float_multiply(slope, slope), sxx), syy);
    float cross = float_multiply(float_multiply(record->slope, sxy), TWO);

    record->rms = pll_aging_root_mean(float_subtract(explained, cross),
                                      degrees_of_freedom);
    record->intercept =
        float_subtract_reversed(float_multiply(record->slope, x_mean), y_mean);
  }
  return 0;
}

/* For :KENneth:MEASured? and :HOLDover:TUNCertainty:MEASured?: the
 * measured time uncertainty and its resolution, and whether it is valid
 * (0x430d0). */
uint8_t kenneth_measured_get(float* value, int8_t* resolution) {
  static const int8_t RESOLUTION = -7;

  *resolution = RESOLUTION;
  *value = pll.measured_uncertainty;
  return pll.measured_uncertainty_valid;
}

/* The least and greatest time of the entries of the curve's weight or
 * more, truncated, and their indexes (0x42436). */
void fit_span(aging_curve_state* curve) {
  const efc_ring* history = &pll.efc_history;
  curve->oldest_time = 0;
  curve->newest_time = 0;
  for (int32_t i = 0; i < PLL_AGING_ENTRIES; i++) {
    if (history->weights[i] >= curve->minimum_weight) {
      if (float_compare(unsigned_to_float(curve->newest_time),
                        history->times[i]) < 0 ||
          curve->newest_time == 0) {
        curve->newest_index = i;
        curve->newest_time = float_to_unsigned(history->times[i]);
      }
      if (float_compare(unsigned_to_float(curve->oldest_time),
                        history->times[i]) > 0 ||
          curve->oldest_time == 0) {
        curve->oldest_index = i;
        curve->oldest_time = float_to_unsigned(history->times[i]);
      }
    }
  }
}

/* The history less the curve's log term, regressed on time, into the
 * curve's a, b (with_slope) and rms (0x42798). */
int32_t fit_log_residuals(aging_curve_state* curve, int32_t with_slope) {
  const efc_ring* history = &pll.efc_history;
  float residuals[PLL_AGING_ENTRIES];
  regression_record regression;
  int32_t failed = 0;

  for (int32_t i = 0; i < PLL_AGING_ENTRIES; i++) {
    if (history->weights[i] >= curve->minimum_weight) {
      residuals[i] = float_subtract_reversed(
          float_multiply(curve->c, history->logs[i]), history->averages[i]);
    }
  }
  regression.minimum_weight = curve->minimum_weight;
  regression.x = history->times;
  regression.y = residuals;
  regression.weights = history->weights;
  failed = linear_regression(&regression, with_slope);

  curve->rms = regression.rms;
  curve->a = regression.intercept;
  curve->b = regression.slope;
  return failed;
}

/* The log coefficient's first value and step, from a line's change over
 * the span, at least ten times its rms, and the line's rms (0x42538). */
int32_t fit_log_initial(aging_curve_state* curve) {
  const efc_ring* history = &pll.efc_history;
  static const double RMS_MULTIPLE = 10.0;
  regression_record regression;
  int32_t failed = 0;

  regression.minimum_weight = curve->minimum_weight;
  regression.x = history->times;
  regression.y = history->averages;
  regression.weights = history->weights;
  failed = linear_regression(&regression, 1);
  float change =
      float_multiply(unsigned_to_float(curve->newest_time - curve->oldest_time),
                     regression.slope);

  if (double_compare(
          float_to_double(float_abs(change)),
          double_multiply(RMS_MULTIPLE, float_to_double(regression.rms))) > 0) {
    change = double_to_float(
        double_multiply(RMS_MULTIPLE, float_to_double(regression.rms)));
  }
  curve->c = curve->c_step = float_subtract(
      float_divide(change, history->averages[curve->newest_index]),
      history->averages[curve->oldest_index]);
  curve->rms = regression.rms;
  return failed;
}

/* Fits the history as a line in time, by linear_regression (0x422b6). */
int32_t fit_linear(aging_curve_state* curve) {
  const efc_ring* history = &pll.efc_history;
  regression_record regression;
  int32_t failed = 0;
  float fitted = 0.0f;

  fit_span(curve);
  regression.minimum_weight = curve->minimum_weight;
  regression.x = history->times;
  regression.y = history->averages;
  regression.weights = history->weights;
  failed = linear_regression(&regression, 1);

  curve->a = regression.intercept;
  curve->b = regression.slope;
  curve->c = 0.0f;
  curve->rms = regression.rms;
  fit_evaluate_latest(curve, &fitted);
  return failed;
}

/* Fits the history as a constant, its newest entry of the weight, where
 * the 58503A's took their mean; PLL_AGING_FIT_FAILED and 0 when no entry
 * has the weight (0x42336). */
int32_t fit_constant(aging_curve_state* curve) {
  const efc_ring* history = &pll.efc_history;
  int32_t count = 0;
  int32_t failed = 0;

  fit_span(curve);
  for (int32_t i = 0; i < PLL_AGING_ENTRIES; i++) {
    if (history->weights[i] >= curve->minimum_weight) {
      count++;
    }
  }
  if (count != 0) {
    curve->a = history->averages[curve->newest_index];
  } else {
    curve->a = 0.0f;
    failed = PLL_AGING_FIT_FAILED;
  }
  curve->b = 0.0f;
  curve->c = 0.0f;
  curve->rms = 0.0f;
  return failed;
}

/* A line from the means of the history's newer and older halves, for a
 * full history; its rms over all 64 entries (0x42158). */
int32_t fit_linear_halves(aging_curve_state* curve) {
  const efc_ring* history = &pll.efc_history;
  /* The halves' means are 32 entries apart: their difference over 32
   * entries, of 32 summed each, is the slope. */
  static const uint32_t HALF = PLL_AGING_ENTRIES / 2;
  static const float HALVES_SCALE = 1024.0f;
  static const float ENTRIES = 64.0f;
  static const float MIDDLE_OFFSET = -32.5f;
  static const float DEGREES_OF_FREEDOM = 62.0f;
  float difference = 0.0f;
  float squares = 0.0f;
  float fitted = 0.0f;

  fit_span(curve);
  uint32_t newest = curve->newest_index;
  uint32_t older_end = (newest - HALF) & PLL_AGING_INDEX_MASK;

  for (uint32_t i = newest; i != older_end;
       i = (i - 1) & PLL_AGING_INDEX_MASK) {
    difference = float_add(difference, history->averages[i]);
  }
  float total = difference;

  for (uint32_t i = older_end; i != newest;
       i = (i - 1) & PLL_AGING_INDEX_MASK) {
    difference = float_subtract(difference, history->averages[i]);
    total = float_add(total, history->averages[i]);
  }
  curve->b = float_divide(difference, HALVES_SCALE);
  curve->c = 0.0f;
  float from_middle = float_multiply(
      float_add(history->times[curve->newest_index], MIDDLE_OFFSET), curve->b);

  curve->a = float_subtract(float_divide(total, ENTRIES), from_middle);
  for (int32_t i = 0; i < PLL_AGING_ENTRIES; i++) {
    float line =
        float_add(float_multiply(curve->b, history->times[i]), curve->a);
    float residual = float_subtract_reversed(line, history->averages[i]);

    squares = float_add(squares, float_multiply(residual, residual));
  }
  curve->rms = pll_aging_root_mean(squares, DEGREES_OF_FREEDOM);
  fit_evaluate_latest(curve, &fitted);
  return 0;
}

/* The vertex of the parabola through three points, or
 * PLL_AGING_FIT_FAILED and zeros if two share an x or the points are
 * in line.  With the parabola's curvature zero it gives the line
 * through the outer two's crossing of zero instead, and fails if their
 * y are equal (0x4282e): the Z3815A 4010's, where the 58503A 3704's
 * tests the y before any. */
int32_t fit_three_point(three_point_fit* fit) {
  static const float TWO = 2.0f;
  int32_t failed = 0;
  float x0 = fit->x[0];
  float x1 = fit->x[1];
  float x2 = fit->x[2];
  float y0 = fit->y[0];
  float y1 = fit->y[1];
  float y2 = fit->y[2];
  float numerator = float_subtract(
      float_multiply(float_subtract(y0, y1), float_subtract(x1, x2)),
      float_multiply(float_subtract(y1, y2), float_subtract(x0, x1)));
  float denominator = float_subtract(
      float_multiply(
          float_subtract(float_multiply(x0, x0), float_multiply(x1, x1)),
          float_subtract(x1, x2)),
      float_multiply(
          float_subtract(float_multiply(x1, x1), float_multiply(x2, x2)),
          float_subtract(x0, x1)));

  if (float_compare(x0, x1) == 0 || float_compare(x1, x2) == 0 ||
      float_compare(x2, x0) == 0 || pll_is_zero(denominator) ||
      pll_is_zero(numerator)) {
    fit->vertex_x = 0.0f;
    fit->vertex_y = 0.0f;
    failed = PLL_AGING_FIT_FAILED;
  } else {
    float curvature = float_divide(numerator, denominator);

    if (!pll_is_zero(curvature)) {
      fit->vertex_x = float_subtract(
          float_divide(float_add(x0, x2), TWO),
          float_divide(float_divide(float_divide(float_subtract(y0, y2),
                                                 float_subtract(x0, x2)),
                                    TWO),
                       curvature));
      fit->vertex_y = float_subtract_reversed(
          float_multiply(
              float_multiply(float_subtract(x1, fit->vertex_x), curvature),
              float_subtract(x1, fit->vertex_x)),
          y1);
    } else if (float_compare(y2, y0) == 0) {
      fit->vertex_x = 0.0f;
      fit->vertex_y = 0.0f;
      failed = PLL_AGING_FIT_FAILED;
    } else {
      fit->vertex_x = float_divide(
          float_subtract(float_multiply(x0, y2), float_multiply(x2, y0)),
          float_subtract(y2, y0));
      fit->vertex_y =
          float_divide(float_subtract(y2, y0), float_subtract(x2, x0));
    }
  }
  return failed;
}

/* The HQ: from half the summed squares of successive residuals'
 * differences, over the fitted span, the rms's and the aging's terms
 * combined, for modes 2, 3 and 4, in the EFC's counts per unit
 * fractional frequency (0x42d54).  In others the image stores its
 * frame's unset local (0x430c2), which is volatile so that it is read
 * from the frame as the image reads it, whatever the compiler
 * (docs/firmware/quirks.md, "Reads of what nothing set").  The Z3815A
 * 4010's, but that it takes the EFC's gain as it stands, where the
 * Z3815A's sets it from the OCXO calibration first. */
void fit_quality(aging_curve_state* curve) {
  static const double HALF = 0.5;
  static const float SECONDS_PER_DAY = 86400.0f;
  static const double AGING_EXPONENT = 1.5;
  static const double LOG_RATE_SCALE = 0.00025;
  static const float LOG_SPAN_WEIGHT = 345600.0f;
  static const double LINE_RATE_SCALE = 5.5e-05;
  static const float LINE_SPAN_WEIGHT = 259200.0f;
  static const double MARGIN = 2.5;
  float variation = 0.0f;
  int32_t steps = 0;
  float aging_term;
  float span_weight;
  volatile float uncertainty;

  float previous = pll_aging_residual(curve, curve->oldest_index);
  uint32_t end = (curve->newest_index + 1) & PLL_AGING_INDEX_MASK;

  for (uint32_t i = (curve->oldest_index + 1) & PLL_AGING_INDEX_MASK; i != end;
       i = (i + 1) & PLL_AGING_INDEX_MASK) {
    steps++;
    float residual = pll_aging_residual(curve, i);
    double change = float_to_double(float_subtract(residual, previous));

    variation = double_to_float(
        double_add(float_to_double(variation),
                   double_multiply(HALF, double_multiply(change, change))));
    previous = residual;
  }
  float span = float_divide(
      float_multiply(unsigned_to_float(curve->newest_time - curve->oldest_time),
                     SECONDS_PER_DAY),
      PLL_AGING_ENTRIES_PER_DAY);

  if (curve->mode == AGING_FIT_LOG) {
    double rate = pll_aging_rate(steps, variation, LOG_RATE_SCALE);
    double growth =
        pow(float_to_double(float_divide(span, PLL_AGING_SAMPLES_FLOAT)),
            AGING_EXPONENT);

    aging_term = double_to_float(double_divide_reversed(growth, rate));
    span_weight = LOG_SPAN_WEIGHT;
  } else if (curve->mode == AGING_FIT_LINE || curve->mode == AGING_FIT_HALVES) {
    double rate = pll_aging_rate(steps, variation, LINE_RATE_SCALE);
    double growth = pow(
        double_divide_reversed(PLL_AGING_SAMPLES_DOUBLE, float_to_double(span)),
        AGING_EXPONENT);

    aging_term = double_to_float(double_divide_reversed(growth, rate));
    span_weight = LINE_SPAN_WEIGHT;
  } else {
    curve->predicted_uncertainty = uncertainty;
    return;
  }
  double span_factor = sqrt(float_to_double(float_divide(span_weight, span)));
  double rms_rate = float_to_double(float_divide(
      float_multiply(curve->rms, SECONDS_PER_DAY), efc_gains.reciprocal_fine));
  float rms_term = double_to_float(double_multiply(span_factor, rms_rate));
  float sum = float_add(float_multiply(rms_term, rms_term),
                        float_multiply(aging_term, aging_term));

  uncertainty =
      double_to_float(double_multiply(MARGIN, sqrt(float_to_double(sum))));
  curve->predicted_uncertainty = uncertainty;
}

/* Fits the oscillator's aging curve to the history, for the curv task:
 * a line and its HQ once the newest well weighted entry is past four
 * days and more than two are; else the better of a line and a log curve
 * of the well weighted entries, more than five, or of all, more than ten;
 * else a line through more than three well weighted, or the newest entry
 * as a constant.  Then measured_uncertainty_update takes the fit for the
 * measured time uncertainty (0x41f00).  The Z3816A 4001's tests a full
 * history for its halves first, the oldest entry's time, and takes the
 * line through three entries of any weight; the Z3815A 4010's fits a
 * line only past half a day. */
void aging_fit(void) {
  /* An entry's time of four days (32 entries a day), and the entries
   * each fit takes more than. */
  static const uint32_t FOUR_DAYS = 128;
  static const int32_t FEW_WELL_WEIGHTED = 2;
  static const int32_t SOME_WELL_WEIGHTED = 5;
  static const int32_t SOME_ENTRIES = 10;
  static const int32_t LINE_WELL_WEIGHTED = 3;
  int32_t well_weighted = 0;
  int32_t entries = 0;
  const efc_ring* history = &pll.efc_history;
  uint32_t failed;

  aging_curve.minimum_weight = PLL_AGING_WEIGHT_MOST;
  fit_span(&aging_curve);
  for (int32_t i = 0; i < PLL_AGING_ENTRIES; i++) {
    if (history->weights[i] >= PLL_AGING_WEIGHT_MOST) {
      well_weighted++;
    }
    if (history->weights[i] >= PLL_AGING_WEIGHT_PARTIAL) {
      entries++;
    }
  }
  if (aging_curve.newest_time > FOUR_DAYS &&
      well_weighted > FEW_WELL_WEIGHTED) {
    aging_curve.minimum_weight = PLL_AGING_WEIGHT_MOST;
    failed = fit_linear(&aging_curve);
    aging_curve.mode = AGING_FIT_LINE;
    fit_quality(&aging_curve);
  } else if (well_weighted > SOME_WELL_WEIGHTED) {
    failed = pll_aging_fit_best(PLL_AGING_WEIGHT_MOST, well_weighted);
  } else if (entries > SOME_ENTRIES) {
    failed = pll_aging_fit_best(PLL_AGING_WEIGHT_PARTIAL, well_weighted);
  } else {
    if (well_weighted > LINE_WELL_WEIGHTED) {
      aging_curve.minimum_weight = PLL_AGING_WEIGHT_MOST;
      failed = fit_linear(&aging_curve);
      aging_curve.mode = AGING_FIT_FEW;
    } else {
      aging_curve.minimum_weight = PLL_AGING_WEIGHT_PARTIAL;
      failed = fit_constant(&aging_curve);
      aging_curve.mode = AGING_FIT_CONSTANT;
    }
    aging_curve.predicted_uncertainty = PLL_AGING_UNFITTED_UNCERTAINTY;
  }
  measured_uncertainty_update();
  if (pll_debug_enabled != 0) {
    if (failed != PLL_AGING_FIT_FAILED) {
      char message[80];

      debug_sprintf(message, "pts= %d a= %.1f b= %.1f c= %.1f rms= %.1f\r\n",
                    well_weighted, float_to_double(aging_curve.a),
                    float_to_double(aging_curve.b),
                    float_to_double(aging_curve.c),
                    float_to_double(aging_curve.rms));
      task_dmessage(message);
      debug_sprintf(message, "HQ= %.1e mode= %d\r\n",
                    float_to_double(aging_curve.predicted_uncertainty),
                    (uint8_t)aging_curve.mode);
      task_dmessage(message);
    } else {
      task_dmessage("failed line fit\r\n");
    }
  }
}

/* Takes the curv task's fit into pll when it has signaled one is done,
 * with the aging term, the fit's slope at the present uptime, and then
 * ptest_update (0x41e40). */
void aging_fit_collect(void) {
  if (psos_get_v(PLL_AGING_FIT_EVENT, 0, NULL) == 0) {
    pll.efc_history.fit_a = aging_curve.a;
    pll.efc_history.fit_b = aging_curve.b;
    pll.efc_history.fit_c = aging_curve.c;
    pll.predicted_uncertainty = aging_curve.predicted_uncertainty;
    pll.aging_term = float_add(
        float_divide(
            float_multiply(pll.efc_history.fit_c, PLL_AGING_SAMPLES_FLOAT),
            unsigned_to_float(get_uptime())),
        pll.efc_history.fit_b);
    ptest_update();
  }
}

/* The fitted curve at the newest entry, b y + c w, through fitted, and a
 * moved so the curve meets that entry (0x424d2). */
void fit_evaluate_latest(aging_curve_state* curve, float* fitted) {
  const efc_ring* history = &pll.efc_history;

  *fitted =
      float_add(float_multiply(unsigned_to_float(curve->newest_time), curve->b),
                float_multiply(curve->c, history->logs[curve->newest_index]));
  curve->a = float_subtract(history->averages[curve->newest_index], *fitted);
}

/* Samples, one a second, to an entry; an entry's time is the uptime in
 * these. */
static const uint16_t PLL_AGING_SAMPLES = 2700;

static const uint8_t PLL_AGING_WEIGHT_FULL = 3;

/* An entry's log term from its time t, over 1: ln(t - 1) + t ln(t / (t -
 * 1)) - 1. */
static float pll_aging_log_term(float time) {
  static const float MINUS_ONE = -1.0f;
  static const double MINUS_ONE_DOUBLE = -1.0;

  float ratio = float_divide_reversed(float_add(time, MINUS_ONE), time);
  double scaled =
      double_multiply(log(float_to_double(ratio)), float_to_double(time));
  double sum =
      double_add(log(float_to_double(float_add(time, MINUS_ONE))), scaled);

  return double_to_float(double_add(MINUS_ONE_DOUBLE, sum));
}

/* Once a second: takes a fit the curv task has done, and while
 * collecting sums the EFC less its current term, in normal
 * PLL or start-up PLL past settling, and each 2700 seconds of uptime
 * stores their average as an entry of the history, the entry it replaces
 * kept, with its weight, time and log term, and signals the curv task
 * (0x41a20).  The Z3815A 4010's, each sample summed less the first,
 * pll.efc_history.efc_first, and added back to the average, an interval
 * with nothing summed calling ptest_check; but that it does not sum while
 * standby_from_unlock as the Z3815A's does with the switch word's bit 11,
 * counts no samples but those summed, and a weight
 * is partial until 13500 s of uptime, five entries, where the Z3815A's
 * waits 35100 s and the 58503A 3704's 10800 s. */
void efc_history_update(void) {
  /* Of an entry's samples, a quarter or more summed make its weight
   * more than partial, as does an uptime of five entries. */
  static const uint16_t QUARTER_SAMPLES = 675;
  static const uint32_t PARTIAL_UPTIME = 13500;
  static const float MINUS_ONE = -1.0f;
  char message[100];

  aging_fit_collect();
  switch (pll.aging_state) {
    case PLL_AGING_START:
      pll.aging_state = PLL_AGING_SETTLING;
      pll.predicted_uncertainty = PLL_AGING_UNFITTED_UNCERTAINTY;
      return;
    case PLL_AGING_SETTLING:
      if (pll.efc_history.loop_settled == 1) {
        pll.efc_history.next_entry_uptime = get_uptime() + PLL_AGING_SAMPLES;
        pll.aging_state = PLL_AGING_COLLECTING;
      }
      return;
    case PLL_AGING_COLLECTING:
      break;
    default:
      return;
  }

  float current = adc_average(ADC_OSCILLATOR_CURRENT);

  if (pll.stage == PLL_STAGE_NORMAL_PLL ||
      (pll.stage == PLL_STAGE_STARTUP_PLL &&
       pll.startup_state != PLL_STARTUP_SETTLING)) {
    if (pll.efc_history.summed_count == 0) {
      pll.efc_history.efc_first = pll_efc_less_current_term(current);
      pll.efc_history.efc_sum = 0.0f;
    }
    float_add_in_place(&pll.efc_history.efc_sum,
                       float_subtract(pll_efc_less_current_term(current),
                                      pll.efc_history.efc_first));
    pll.efc_history.summed_count++;
  } else if (pll.efc_history.summed_count == 0) {
    float_add_in_place(&pll.efc_history.efc_sum,
                       pll_efc_less_current_term(current));
  }

  uint32_t uptime = get_uptime();
  if (uptime < pll.efc_history.next_entry_uptime) {
    return;
  }
  pll.efc_history.next_entry_uptime += PLL_AGING_SAMPLES;

  if (pll.efc_history.summed_count == 0) {
    if (pll_debug_enabled != 0) {
      double tfom = float_to_double(pll.tfom);
      float time = float_divide(unsigned_to_float(get_uptime()),
                                PLL_AGING_SAMPLES_FLOAT);
      double days =
          float_to_double(float_divide(time, PLL_AGING_ENTRIES_PER_DAY));
      double average = float_to_double(
          float_divide(pll.efc_history.efc_sum, PLL_AGING_SAMPLES_FLOAT));

      debug_sprintf(message,
                    "e_avg= %.1f time= %f weight= %d log= %.2f  tfom= %.1e\r\n",
                    average, days, 0, 0.0, tfom);
      task_dmessage(message);
    }
    ptest_check();
  } else {
    uint8_t entry = pll.efc_history.stop_ptr;

    pll.efc_history.replaced_time = pll.efc_history.times[entry];
    pll.efc_history.replaced_average = pll.efc_history.averages[entry];
    pll.efc_history.replaced_weight = pll.efc_history.weights[entry];
    if ((pll.efc_history.summed_count < QUARTER_SAMPLES &&
         pll.efc_history.summed_count != 0) ||
        get_uptime() < PARTIAL_UPTIME) {
      pll.efc_history.weights[entry] = PLL_AGING_WEIGHT_PARTIAL;
    } else if (pll.efc_history.summed_count == PLL_AGING_SAMPLES) {
      pll.efc_history.weights[entry] = PLL_AGING_WEIGHT_FULL;
    } else if (pll.efc_history.summed_count >= QUARTER_SAMPLES) {
      pll.efc_history.weights[entry] = PLL_AGING_WEIGHT_MOST;
    }
    pll.efc_history.averages[entry] = float_add(
        float_divide_reversed(unsigned_to_float(pll.efc_history.summed_count),
                              pll.efc_history.efc_sum),
        pll.efc_history.efc_first);
    float time = double_to_float(double_divide_reversed(
        PLL_AGING_SAMPLES_DOUBLE, unsigned_to_double(uptime)));

    pll.efc_history.times[entry] = time;
    pll.efc_history.logs[entry] =
        uptime <= PLL_AGING_SAMPLES ? MINUS_ONE : pll_aging_log_term(time);
    if (pll_debug_enabled != 0) {
      double tfom = float_to_double(pll.tfom);
      double log_term = float_to_double(pll.efc_history.logs[entry]);
      uint32_t weight = pll.efc_history.weights[entry];
      double days =
          float_to_double(float_divide(time, PLL_AGING_ENTRIES_PER_DAY));
      double average = float_to_double(pll.efc_history.averages[entry]);

      debug_sprintf(message,
                    "e_avg= %.1f time= %f weight= %d log= %.2f tfom= %.1e\r\n",
                    average, days, weight, log_term, tfom);
      task_dmessage(message);
    }
    pll.efc_history.stop_ptr =
        (pll.efc_history.stop_ptr + 1) & PLL_AGING_INDEX_MASK;
    if (pll.efc_history.stop_ptr == pll.efc_history.start_ptr) {
      pll.efc_history.start_ptr =
          (pll.efc_history.start_ptr + 1) & PLL_AGING_INDEX_MASK;
    }
    curv_signal();
  }
  pll.efc_history.efc_first = 0.0f;
  pll.efc_history.summed_count = 0;
  pll.efc_history.efc_sum = 0.0f;
}
