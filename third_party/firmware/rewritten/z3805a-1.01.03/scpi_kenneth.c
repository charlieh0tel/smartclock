/* From the 58503B 1.01.04's rewritten/scpi_kenneth.c, the Z3805A 1.01.03's
 * own beside common/'s: of its functions, those the Z3805A 1.01.03's code
 * carries identical or relocated
 * (docs/records/firmware-z3805a-1.01.03-waves.md, "The link list").  Its
 * comments' addresses are the Z3805A 1.01.03's, but where they name another
 * image.  Each keeps its generated prototype. */

/* :KENneth:MEASured?: the measured time uncertainty and its resolution,
 * a signed power of ten; -230, Data corrupt or stale, while
 * kenneth_measured_get has none.  Unlike :KENneth:PREDicted?, it leaves
 * the interrupt mask as it is (0x315e4). */
int32_t scpi_query_KENneth_MEASured(void* parameters, void* response,
                                    scpi_call* call) {
  scpi_float_resolution* uncertainty = response;
  int8_t resolution;

  if (kenneth_measured_get(&uncertainty->value, &resolution) != 0) {
    uncertainty->resolution = resolution;
  } else {
    return scpi_query_failed(STATUS_DATA_CORRUPT_OR_STALE, call);
  }
  return 0;
}
