/* The 58501A prototype's settings' server, 0x41468 to 0x41764: what the
 * SCPI handlers and the console ask of the loop's task on pllc_exchange,
 * by a descriptor in ROM (docs/firmware/58501a.md, "The configuration
 * block"). */
#include "firmware.h"

/* A descriptor's first byte. */
enum { SETTING_NUMBER = 1, SETTING_CHOICE = 2, SETTING_ACTION = 3 };
/* Its flags. */
enum { SETTING_TELL_GPS = 1, SETTING_SAVE = 2 };
/* The request codes settings_send_to_gps knows. */
enum {
  GPS_MASK_ANGLE = 6,
  GPS_POSITION = 0x12,
  GPS_POSITION_HOLD = 0x13,
  GPS_ANTENNA_DELAY = 0x19
};

/* A number's descriptor, 0x2a bytes, those of nv_numeric_fields. */
typedef struct __attribute__((packed)) number_setting {
  uint8_t type;
  int8_t last_index;
  int8_t width; /* its bits in the EEPROM's block, negative if signed */
  uint8_t unused;
  uint32_t* minimum;
  uint32_t* maximum;
  /* checks the value, clamping it, and returns what to store */
  uint32_t (*check)(uint32_t* value, int32_t index, uint32_t* minimum,
                    uint32_t* maximum, void* scale, int32_t source);
  void (*changed)(int32_t unset, int32_t index, int32_t source); /* +0x10 */
  uint32_t* value;                                               /* +0x14 */
  void (*done)(void);                                            /* +0x18 */
  uint16_t flags;                                                /* +0x1c */
  int8_t gps_code;                                               /* +0x1e */
  uint8_t unused_1f[5];
  uint8_t is_integer; /* +0x24: takes the request's integer, not its real */
  uint8_t unused_25;
  uint8_t* scale; /* +0x26: eight bytes an index */
} number_setting;

/* A choice's, 0x18 bytes, those of nv_choice_fields. */
typedef struct __attribute__((packed)) choice_setting {
  uint8_t type;
  int8_t last_index;
  int8_t width;
  int8_t maximum;
  void (*changed)(void);                       /* +0x04 */
  int8_t* value;                               /* +0x08 */
  void (*done)(int32_t index, int32_t source); /* +0x0c */
  uint16_t flags;                              /* +0x10 */
  int8_t gps_code;                             /* +0x12 */
  uint8_t unused[5];
} choice_setting;

/* An action's, 6 bytes. */
typedef struct __attribute__((packed)) action_setting {
  uint8_t type;
  int8_t last_index;
  void (*action)(int32_t index, int32_t source);
} action_setting;

/* 0x41468 */
void settings_action(settings_request* request, action_setting* setting) {
  setting->action(request->index, request->source);
}

/* 0x4148a: stores a choice; whether it changed.  For one above the
 * maximum the image returns whatever D0 held, here 0. */
uint8_t settings_choice(settings_request* request, choice_setting* setting) {
  if (request->choice > setting->maximum) {
    return 0;
  }
  int8_t* value = setting->value + request->index;
  uint8_t changed = request->choice != *value;
  *value = request->choice;
  if (changed) {
    setting->done(request->index, request->source);
  }
  return changed;
}

/* 0x414d8: stores a number, as its check leaves it.  The first argument
 * of changed, which none reads, is what the image's D3 held. */
void settings_numeric(settings_request* request, number_setting* setting) {
  int32_t index = request->index;
  uint32_t value = setting->is_integer == 0 ? request->real : request->integer;
  uint32_t* cell = setting->value + index;
  *cell = setting->check(&value, index, setting->minimum + index,
                         setting->maximum + index, setting->scale + 8 * index,
                         request->source + 2);
  setting->changed(0, index, request->source);
  setting->done();
}

/* 0x41562: a setting's value from nv_settings to the engine; the answer
 * comes to pllp_task. */
void settings_send_to_gps(int8_t code) {
  gps_message message;
  switch (code) {
    case GPS_MASK_ANGLE:
      settings_gps_arguments[0] = nv_settings.elevation_mask;
      break;
    case GPS_POSITION:
      settings_gps_arguments[0] = nv_settings.position[0];
      settings_gps_arguments[1] = nv_settings.position[1];
      settings_gps_arguments[2] = nv_settings.position[2];
      settings_gps_arguments[3] = 0;
      break;
    case GPS_POSITION_HOLD:
      settings_gps_arguments[0] = (int8_t)nv_settings.position_hold;
      break;
    case GPS_ANTENNA_DELAY:
      settings_gps_arguments[0] = nv_settings.antenna_delay;
      break;
    default:
      return;
  }
  message.kernel[0] = 0;
  message.kernel[1] = 0;
  message.code = code;
  message.query = 0;
  message.result = 1;
  message.sender = SENDER_SETTINGS;
  message.arguments = settings_gps_arguments;
  settings_error = psos_send_x(gpsx_exchange, &message) & 0xff;
  settings_awaiting_gps = settings_error == 0;
}

/* 0x4162c: one request, if there is one.  The SCPI task is told at once
 * unless the engine is to be told, when pllp_task does as it answers. */
void settings_serve(uint8_t* awaiting_gps) {
  settings_request request;
  uint8_t changed = 0;
  settings_awaiting_gps = 0;
  settings_error = psos_request_x(pllc_exchange, &request, 1, 0) & 0xff;
  if (settings_error != 0) {
    return;
  }
  settings_current = request.setting;
  if (request.index > (int8_t)request.setting[1]) {
    fatal_error("do_scpi_cmd() -- input index > max index");
  } else if (settings_current[0] == SETTING_CHOICE) {
    changed = settings_choice(&request, (choice_setting*)settings_current);
  } else if (settings_current[0] == SETTING_ACTION) {
    settings_action(&request, (action_setting*)settings_current);
  } else if (settings_current[0] == SETTING_NUMBER) {
    if (request.form == 1) {
      changed = 1;
      settings_numeric(&request, (number_setting*)settings_current);
    } else {
      fatal_error("do_scpi_cmd() -- unknown entry type");
    }
  }
  if (changed) {
    int is_choice = settings_current[0] == SETTING_CHOICE;
    uint16_t flags = is_choice ? ((choice_setting*)settings_current)->flags
                               : ((number_setting*)settings_current)->flags;
    if (flags & SETTING_SAVE) {
      nv_save();
    }
    if (flags & SETTING_TELL_GPS) {
      settings_send_to_gps(settings_current[0] == SETTING_CHOICE
                               ? ((choice_setting*)settings_current)->gps_code
                               : ((number_setting*)settings_current)->gps_code);
    }
  }
  if (settings_awaiting_gps == 0) {
    psos_signal_v(task_scpi, SIGNAL_SETTING_DONE);
  }
  *awaiting_gps = settings_awaiting_gps;
}

/* 0x4175a */
void position_send(void) { settings_send_to_gps(GPS_POSITION); }

/* 0x42f66: the position hold setting's hook. */
void position_hold_changed(void) {
  if (nv_settings.position_hold != 0) {
    survey_start_requested = 0;
    survey_stop_requested = 1;
  } else {
    survey_start_requested = 1;
    survey_stop_requested = 0;
  }
}
