/* installer/installer_scpi_format.c's functions that are this image's own: the
 * rest are common/installer/installer_scpi_format.c's, the same in every image
 * (docs/firmware/rewrite.md, "Shared C").  Written by hand in place of the
 * decompiler's (docs/firmware/rewrite.md, "Hand-written C"); each keeps its
 * generated prototype. */

/* Writes a query's response items through their formatters, separated
 * by commas, first emptying the echo of the output's source, as
 * scpi_format_response does (installer::0x10727e). */
int32_t installer_scpi_format_response(scpi_port* output,
                                       scpi_response_item* item,
                                       scpi_call* call) {
  int16_t offset = 0;

  installer_scpi_echo_length()[installer_scpi_input_source(output)] = 0;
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
