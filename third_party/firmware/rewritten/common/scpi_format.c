/* The SCPI response formatters, written by hand in place of the
 * decompiler's (docs/firmware/rewrite.md, "Hand-written C";
 * docs/firmware/modules.md, `applications/scpi/format`).  The exported C
 * includes this file after its own, so the types and prototypes it
 * declares are in scope; each function here keeps its generated
 * prototype.  scpi_format.h holds the bodies its installer copies
 * share. */

/* The text scpi_real_to_text gives with every digit (scpi.h's
 * SCPI_REAL_DOUBLE_DIGITS): its length past them, the sign, the point,
 * "E", the exponent's sign and three digits, and the room for a double's
 * and a float's.  The sizes are arrays', so #define. */
static const int16_t SCPI_REAL_TEXT_OVERHEAD = 4 + 3;

#define SCPI_REAL_TEXT_SIZE 24

#define SCPI_REAL_FLOAT_TEXT_SIZE 20

/* A double as NR3 text, through scpi_real_to_text. */
static uint32_t scpi_engine_real_to_text(double value, char* text,
                                         int16_t digits, int16_t resolution) {
  /* Three exponent digits, and 1 for "+0.dE" in place of "+dE" with
   * one digit. */
  static const int16_t REAL_EXPONENT_DIGITS = 3;
  static const int16_t REAL_POINT_ALWAYS = 1;

  return scpi_real_to_text(value, (uint8_t*)text, digits, REAL_EXPONENT_DIGITS,
                           resolution, REAL_POINT_ALWAYS);
}

/* A string as it is. */
int32_t scpi_format_text(scpi_port* output, char** value) {
  return scpi_engine_format_text(output, value);
}

/* A string in double quotes, each quote doubled. */
int32_t scpi_format_string(scpi_port* output, char** value) {
  return scpi_engine_format_string(output, value);
}

/* 0 or 1. */
int32_t scpi_format_boolean(scpi_port* output, int16_t* value) {
  output->methods->put(output, *value != 0 ? '1' : '0');
  return 0;
}

/* Text of a given length, a scpi_token_string's layout; ends the
 * response, which scpi_interpret takes as -440, Query UNTERMINATED
 * after indefinite response, for anything after it. */
int32_t scpi_format_counted_text(scpi_port* output, scpi_token_string* text) {
  return scpi_engine_format_counted_text(output, text);
}

/* The keyword for a value, from the node's list: the value's index, or
 * the keyword the list maps it from. */
int32_t scpi_format_choice(scpi_port* output, int16_t* value,
                           scpi_choices* choices) {
  if (choices == 0 || choices->keywords == 0) {
    return STATUS_SCPI_NO_LIST;
  }
  if (choices->values == 0) {
    char* keyword = choices->keywords[*value];

    scpi_engine_write(output, keyword, scpi_engine_length(keyword));
    return 0;
  }
  for (int16_t index = 0; choices->keywords[index] != 0; index++) {
    if (choices->values[index] == *value) {
      scpi_engine_write(output, choices->keywords[index],
                        scpi_engine_length(choices->keywords[index]));
      return 0;
    }
  }
  return STATUS_SCPI_FORMAT_FAILED;
}

/* A sign, + or -, before a long's digits. */
int32_t scpi_format_long(scpi_port* output, int32_t* value) {
  return scpi_engine_format_long(output, value);
}

/* A short, through scpi_format_long. */
int32_t scpi_format_short(scpi_port* output, int16_t* value) {
  return scpi_engine_format_short(output, value);
}

/* + before an unsigned long's digits. */
int32_t scpi_format_unsigned_long(scpi_port* output, uint32_t* value) {
  return scpi_engine_format_unsigned_long(output, value);
}

/* An unsigned short, through scpi_format_unsigned_long. */
int32_t scpi_format_unsigned_short(scpi_port* output, uint16_t* value) {
  return scpi_engine_format_unsigned_short(output, value);
}

/* A definite-length block: #, the count of the length's digits, the
 * length, then the data. */
int32_t scpi_format_block(scpi_port* output, scpi_block* block) {
  static const char BLOCK_START = '#';
  char header[SCPI_BLOCK_HEADER_SIZE];
  int16_t start;

  if (scpi_unsigned_to_digits(block->length, header, &start) != 0) {
    return STATUS_SCPI_FORMAT_FAILED;
  }
  char count = SCPI_DIGITS_END - start;

  header[--start] = '0' + count;
  header[--start] = BLOCK_START;
  scpi_engine_write(output, &header[start], count + 2);
  output->methods->write_block(output, block->data, block->length);
  return 0;
}

/* Doubles, comma-separated, by scpi_format_double. */
int32_t scpi_format_double_array(scpi_port* output, scpi_array* doubles) {
  int32_t index = 0;
  double* value = doubles->values;
  const int32_t count = doubles->count;

  for (; index < count; index++, value++) {
    if (index != 0) {
      output->methods->put(output, SCPI_SEPARATOR);
    }
    int32_t error = scpi_format_double(output, value);

    if (error != 0) {
      return error;
    }
  }
  return 0;
}

/* Shorts, comma-separated, by scpi_format_short. */
int32_t scpi_format_short_array(scpi_port* output, scpi_array* shorts) {
  int32_t index = 0;
  int16_t* value = shorts->values;
  const int32_t count = shorts->count;

  for (; index < count; index++, value++) {
    if (index != 0) {
      output->methods->put(output, SCPI_SEPARATOR);
    }
    int32_t error = scpi_format_short(output, value);

    if (error != 0) {
      return error;
    }
  }
  return 0;
}

/* Doubles, comma-separated, by scpi_format_double_resolution, each to
 * its own resolution. */
int32_t scpi_format_resolution_array(scpi_port* output,
                                     scpi_resolution_array* doubles) {
  int32_t index = 0;
  double* value = doubles->values;
  int16_t* resolution = doubles->resolutions;
  const int32_t count = doubles->count;

  for (; index < count; index++, value++, resolution++) {
    if (index != 0) {
      output->methods->put(output, SCPI_SEPARATOR);
    }
    int32_t error = scpi_format_double_resolution(output, value, resolution);

    if (error != 0) {
      return error;
    }
  }
  return 0;
}

/* By its kind, a block, a double array or a short array; 0 for another
 * kind. */
int32_t scpi_format_array(scpi_port* output, scpi_array_record* array) {
  int32_t error;

  switch (array->kind) {
    case SCPI_ARRAY_BLOCK:
      error = scpi_format_block(output, array->array);
      break;
    case SCPI_ARRAY_DOUBLES:
      error = scpi_format_double_array(output, array->array);
      break;
    case SCPI_ARRAY_SHORTS:
      error = scpi_format_short_array(output, array->array);
      break;
    default:
      error = 0;
      break;
  }
  return error;
}

/* A block or resolution array response with the routine that releases
 * it once written, as scpi_format_resolution_array_record takes it. */
typedef struct scpi_format_released_array {
  int8_t kind; /* +0x00: the jump table at
                  scpi_format_resolution_array_record+0x20 */
  uint8_t unused;
  void* array;           /* +0x02: a scpi_block or scpi_resolution_array */
  void (*release)(void); /* +0x06 */
} scpi_format_released_array;

_Static_assert(sizeof(scpi_format_released_array) == 10,
               "scpi_format_released_array");

/* scpi_format_resolution_array_record's kinds. */
enum {
  SCPI_RELEASED_BLOCK = 0,
  SCPI_RELEASED_RESOLUTION_ARRAY = 1,
};

/* By its kind, a block or a resolution array, 0 for another kind, then
 * the record's release, whatever the kind. */
int32_t scpi_format_resolution_array_record(scpi_port* output, char* record) {
  scpi_format_released_array* response = (scpi_format_released_array*)record;
  int32_t error;

  switch (response->kind) {
    case SCPI_RELEASED_BLOCK:
      error = scpi_format_block(output, response->array);
      break;
    case SCPI_RELEASED_RESOLUTION_ARRAY:
      error = scpi_format_resolution_array(output, response->array);
      break;
    default:
      error = 0;
      break;
  }
  response->release();
  return error;
}

/* A double, to every one of 15 digits. */
int32_t scpi_format_double(scpi_port* output, double* value) {
  char text[SCPI_REAL_TEXT_SIZE];
  int32_t error = scpi_engine_real_to_text(
      *value, text, SCPI_REAL_DOUBLE_DIGITS, SCPI_REAL_EVERY_DIGIT);

  if (error != 0) {
    return error;
  }
  scpi_engine_write(output, text,
                    SCPI_REAL_DOUBLE_DIGITS + SCPI_REAL_TEXT_OVERHEAD);
  return 0;
}

/* A float, to every one of 6 digits. */
int32_t scpi_format_float(scpi_port* output, float* value) {
  double wide = float_to_double(*value);
  char text[SCPI_REAL_FLOAT_TEXT_SIZE];
  int32_t error = scpi_engine_real_to_text(wide, text, SCPI_REAL_FLOAT_DIGITS,
                                           SCPI_REAL_EVERY_DIGIT);

  if (error != 0) {
    return error;
  }
  scpi_engine_write(output, text,
                    SCPI_REAL_FLOAT_DIGITS + SCPI_REAL_TEXT_OVERHEAD);
  return 0;
}

/* A double to so many digits, or to 15 and a resolution, as its record
 * says. */
int32_t scpi_format_double_precision(scpi_port* output,
                                     scpi_precise_double* value) {
  char text[SCPI_REAL_TEXT_SIZE];
  int32_t error;

  if (value->to_digits == 0) {
    error = scpi_engine_real_to_text(value->value, text,
                                     SCPI_REAL_DOUBLE_DIGITS, value->precision);
  } else {
    error = scpi_engine_real_to_text(value->value, text, value->precision,
                                     SCPI_REAL_EVERY_DIGIT);
  }
  if (error != 0) {
    return error;
  }
  scpi_engine_write(output, text, scpi_engine_length(text));
  return 0;
}

/* A double to 15 digits and the resolution given. */
int32_t scpi_format_double_resolution(scpi_port* output, double* value,
                                      int16_t* resolution) {
  char text[SCPI_REAL_TEXT_SIZE];
  int32_t error = scpi_engine_real_to_text(
      *value, text, SCPI_REAL_DOUBLE_DIGITS, *resolution);

  if (error != 0) {
    return error;
  }
  scpi_engine_write(output, text, scpi_engine_length(text));
  return 0;
}

/* A float to 6 digits and the resolution after it. */
int32_t scpi_format_float_resolution(scpi_port* output,
                                     scpi_float_resolution* real) {
  double wide = float_to_double(real->value);
  char text[SCPI_REAL_FLOAT_TEXT_SIZE];
  int32_t error = scpi_engine_real_to_text(wide, text, SCPI_REAL_FLOAT_DIGITS,
                                           real->resolution);

  if (error != 0) {
    return error;
  }
  scpi_engine_write(output, text, scpi_engine_length(text));
  return 0;
}
