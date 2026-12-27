/* The Z3805A 3543B's installer/installer_scpi_port.c, the Z3805A 1.01.03's
 * own beside common/'s, whose installer is the 3543B's byte for byte
 * (docs/records/firmware-z3805a-1.01.03-waves.md, "The export and the checks"):
 * of its functions, those common/ does not hold, the 3543B's own
 * rewritten/z3805a-3543b/installer/installer_scpi_port.c's.  Its comments'
 * installer addresses are the 3543B's, which are this image's; a primary
 * address is moved to this image's.  Each keeps its generated prototype. */

/* The installer's copies of the SCPI prompt's routines
 * (`applications/scpi/port`; scpi_port.c has the primary's), on the
 * installer's prompt and status model.  Written by hand in place of the
 * decompiler's (docs/firmware/rewrite.md, "Hand-written C"); each keeps
 * its generated prototype. */

/* installer/installer_scpi_port.c's functions that are this image's own: the
 * rest are common/installer/installer_scpi_port.c's, the same in every image
 * (docs/firmware/rewrite.md, "Shared C").  Written by hand in place of the
 * decompiler's (docs/firmware/rewrite.md, "Hand-written C"); each keeps its
 * generated prototype. */

/* Prompts again when the status model that changed is the main one
 * (installer::0x1076f4). */
void installer_status_prompt_refresh(status_model* status, int32_t error,
                                     uint32_t unused) {
  if (status == installer_status_object) {
    installer_scpi_prompt(error);
  }
}

/* Sets RQS in the status byte while another bit of it is enabled.
 * Unlike status_update_rqs it keeps no status_request_service
 * (installer::0x107656). */
void installer_status_update_rqs(void) {
  const bool request =
      (installer_status_byte & installer_service_request_enable &
       ~STATUS_BYTE_REQUEST_SERVICE)
          ? 1
          : 0;

  if (request) {
    installer_status_byte |= STATUS_BYTE_REQUEST_SERVICE;
  } else {
    installer_status_byte &= ~STATUS_BYTE_REQUEST_SERVICE;
  }
}

/* The console port's read: the next character of the line, reading a
 * line once the last is used, SCPI_PORT_END for its end or a read
 * error, which it reports; the last again once
 * installer_scpi_input_ended has marked it.  Unlike console_port_read
 * it prompts with no switch, and its conditions are the installer's
 * (installer::0x1074b6). */
int16_t installer_console_port_read(void) {
  if (installer_scpi_input_repeat != 0) {
    installer_scpi_input_repeat = 0;
    return installer_scpi_last_input;
  }
  uint8_t errors = 0;

  if (installer_scpi_input_next > installer_scpi_input_end) {
    installer_console_write(installer_scpi_prompt_text);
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
    if (errors & SCPI_CONSOLE_BREAK_OR_FRAMING) {
      installer_status_report(INSTALLER_STATUS_FRAMING_ERROR);
    }
    if (errors & SCPI_CONSOLE_OVERRUN) {
      installer_status_report(INSTALLER_STATUS_INPUT_OVERRUN);
    }
    if (errors & SCPI_CONSOLE_PARITY) {
      installer_status_report(INSTALLER_STATUS_PARITY_ERROR);
    }
    if (errors & SCPI_CONSOLE_COMMUNICATION) {
      installer_status_report(INSTALLER_STATUS_COMMUNICATION_ERROR);
    }
  }
  installer_scpi_last_input = character;
  return character;
}

/* Makes the SCPI prompt, with the latest error when there is one. */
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
