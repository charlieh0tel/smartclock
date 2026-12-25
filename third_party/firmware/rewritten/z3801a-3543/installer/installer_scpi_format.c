/* installer/installer_scpi_format.c's functions that are this image's own: the
 * rest are common/installer/installer_scpi_format.c's, the same in every image
 * (docs/firmware/rewrite.md, "Shared C").  Written by hand in place of the
 * decompiler's (docs/firmware/rewrite.md, "Hand-written C"); each keeps its
 * generated prototype. */

/* Writes a query's response items through their formatters, separated
 * by commas, first emptying the console's echo (installer::0x1072ea). */
int32_t installer_scpi_format_response(scpi_port* output,
                                       scpi_response_item* item,
                                       scpi_call* call) {
  int16_t offset = 0;

  if (output == installer_scpi_console_port()) {
    installer_scpi_echo_length = 0;
  } else {
    installer_scpi_port_echo_length = 0;
  }
  for (;;) {
    int32_t error =
        item->format(output, call->response + offset, item->choices, call);

    if (error != 0) {
      return error;
    }
    offset += item->size;
    item++;
    if (item->format == 0) {
      break;
    }
    output->methods->put(output, SCPI_SEPARATOR);
  }
  return 0;
}
