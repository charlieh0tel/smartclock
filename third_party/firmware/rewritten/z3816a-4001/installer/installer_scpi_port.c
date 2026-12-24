/* installer_scpi_port.c's functions that are this image's own: the rest are
 * common/installer/installer_scpi_port.c's, the same in every image
 * (docs/firmware/rewrite.md, "Shared C").  From the 58503A 3704's and the
 * Z3815A 4010's rewritten/installer/installer_scpi_port.c: of its functions,
 * those the Z3816A's code carries (identical or relocated by image_diff, or
 * changed with the same instructions), with the static helpers they use, each
 * the same here but where its comment says otherwise
 * (docs/firmware/z3816a-4001.md, "The link check").  Its comments' addresses
 * are the Z3816A's.  Written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"); each keeps its generated
 * prototype. */

/* Sets installer_scpi_prompt_enabled (installer::0x107ab0). */
void installer_scpi_prompt_set(uint8_t enabled) {
  installer_scpi_prompt_enabled = enabled;
}

/* installer_scpi_prompt_enabled (installer::0x107aba). */
uint8_t installer_scpi_prompt_get(void) {
  return installer_scpi_prompt_enabled;
}

/* installer_status_report(code), whatever the port (installer::0x1074d8). */
uint32_t installer_port_status_report(uint8_t port, int16_t code) {
  return installer_status_report(code);
}

/* Sets the port's prompt setting (installer::0x107542). */
void installer_port_prompt_set(char port, uint8_t enabled) {
  switch (port) {
    case SCPI_PORT_SCI:
      installer_scpi_prompt_set(enabled);
      break;
  }
}

/* Opens the port's session; its port object, or null for another port
 * (installer::0x10756c). */
scpi_port* installer_port_session_init(char port) {
  switch (port) {
    case SCPI_PORT_SCI:
      return installer_scpi_session_init();
    default:
      return NULL;
  }
}

/* The port's object, or null for another port (installer::0x107594). */
scpi_port* installer_port_object(char port) {
  switch (port) {
    case SCPI_PORT_SCI:
      return installer_scpi_console_port();
    default:
      return NULL;
  }
}

/* Sets RQS in a status byte while another bit of it is enabled, else
 * clears it; whatever the port, the installer drives no alarm
 * (installer::0x1075bc). */
void installer_port_update_rqs(uint8_t* status_byte, uint8_t enable,
                               char port) {
  if ((*status_byte & enable & ~STATUS_BYTE_REQUEST_SERVICE) != 0) {
    *status_byte |= STATUS_BYTE_REQUEST_SERVICE;
  } else {
    *status_byte &= ~STATUS_BYTE_REQUEST_SERVICE;
  }
}

/* The console's request for service, from its status byte and enable
 * (installer::0x107d20). */
void installer_status_update_rqs(void) {
  installer_port_update_rqs(&installer_status_byte,
                            installer_service_request_enable, SCPI_PORT_SCI);
}

/* For the SCI, reports the condition of each of
 * installer_port_error_reports' entries whose mask the receive status has
 * a bit of; the last entry's report's result, or 0 when it has none of
 * its bits, or for another port the port less 1, what the switch's
 * compare leaves in D0 (installer::0x1074e6). */
uint32_t installer_port_report_errors(char port, uint8_t status) {
  uint32_t result = port - SCPI_PORT_SCI;

  if (result != 0) {
    return result;
  }
  for (uint8_t index = 0; index < sizeof installer_port_error_reports /
                                      sizeof *installer_port_error_reports;
       index++) {
    result = installer_port_error_reports[index].mask & status;
    if (result != 0) {
      result = installer_port_status_report(
          port, installer_port_error_reports[index].condition);
    }
  }
  return result;
}

/* The console port's read, the primary's sci_scpi_port_read on the
 * installer's state: the next character of the line, reading a line
 * once the last is used, SCPI_PORT_END for its end or a read error,
 * which installer_port_report_errors reports for the SCI; the last
 * again once installer_scpi_input_ended has marked it
 * (installer::0x107bb6).  The image sets the result's low word alone,
 * its callers reading no more. */
int16_t installer_console_port_read(void) {
  if (installer_scpi_input_repeat != 0) {
    installer_scpi_input_repeat = 0;
    return installer_scpi_last_input;
  }
  uint8_t errors = 0;

  if (installer_scpi_input_next > installer_scpi_input_end) {
    if (installer_scpi_prompt_enabled != 0) {
      installer_console_write(installer_scpi_prompt_text);
    }
    installer_scpi_input_next = installer_scpi_input_line;
    installer_scpi_input_end =
        installer_scpi_input_line +
        installer_console_read(installer_scpi_input_line,
                               sizeof installer_scpi_input_line - 1, &errors);
  }
  int16_t character;

  if (errors == 0) {
    character = *installer_scpi_input_next++;
    if (character == 0) {
      character = SCPI_PORT_END;
    }
  } else {
    installer_scpi_input_end = installer_scpi_input_line;
    installer_scpi_input_next = installer_scpi_input_line + 1;
    installer_scpi_input_line[0] = 0;
    character = SCPI_PORT_END;
    installer_port_report_errors(SCPI_PORT_SCI, errors);
  }
  installer_scpi_last_input = character;
  return character;
}

/* Makes the SCPI prompt, with the latest error when there is one
 * (installer::0x107aca).  The Z3815A 4010's. */
void installer_scpi_prompt(int32_t error) {
  if (error != 0) {
    installer_sprintf(installer_scpi_prompt_text, "E%+04d> ", error);
    return;
  }
  char* from = "scpi > ";
  char* to = installer_scpi_prompt_text;

  while ((*to++ = *from++) != 0) {
  }
}

/* Prompts again, whichever status model changed (installer::0x1074ca).
 * The Z3815A 4010's. */
void installer_status_prompt_refresh(status_model* status, int32_t error) {
  installer_scpi_prompt(error);
}
