/* :PTIMe:TCODe:FORMat's keywords the images share, by their indexes in
 * its list, at the same values in each: F1 and F2, the manual's T1 and T2
 * (097-z3801-01, page 4-12).  The head of each image's
 * scpi_tcode_format_choice, whose smartclock.h includes this header inside
 * that enum (docs/firmware/rewrite.md, "Shared C"); the rest is each
 * image's own: the 58503B 1.01.04's, the Z3805A 1.01.03's and the Z3815A
 * 4010's FL1 and FL2, the Z3817A 3752's FL1 to FL3. */
/* clang-format off */
  SCPI_SOURCE_PTIME_F1 = 0,
  SCPI_SOURCE_PTIME_F2 = 1,
    /* clang-format on */
