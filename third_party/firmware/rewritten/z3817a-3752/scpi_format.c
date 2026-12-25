/* From the Z3815A 4010's rewritten/scpi_format.c, the Z3817A 3752's own beside
 * common/'s: of its functions, those the Z3817A's code carries identical or
 * relocated (docs/records/firmware-z3817a-3752-waves.md, "The function check").
 * Its comments' addresses are the Z3817A's, but where they name another image.
 * Each keeps its generated prototype. */

/* Writes a query's response items through their formatters, separated
 * by commas, first emptying the echo of the output's source: the
 * Z3815A's echo counts by source, the SCPI port's and the SCI session's,
 * indexed from the byte before sci_scpi_echo_length, which scpi_input_source's
 * 1, this image's every source, reaches (0x391ce). */
int32_t scpi_format_response(scpi_port* output, scpi_response_item* item,
                             scpi_call* call) {
  int16_t offset = 0;

  ((uint8_t*)&sci_scpi_echo_length -
   REQUEST_SOURCE_SCI)[scpi_input_source(output)] = 0;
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
