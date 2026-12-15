/* installer/installer_main.c's functions that are this image's own: the rest
 * are common/installer/installer_main.c's, the same in every image
 * (docs/firmware/rewrite.md, "Shared C").  Written by hand in place of the
 * decompiler's (docs/firmware/rewrite.md, "Hand-written C"); each keeps its
 * generated prototype. */

/* The installer's root task, as root_task: enables the periodic
 * interrupt, sets the status system up, starts the spool and the SCPI
 * task and clears the output latch's bit 6, then counts its idle loops forever
 * (installer::0x100d3a). */
void installer_root_task(void) {
  /* The latch's bit 6, which the Z3815A 4010's smartclock.h names
   * LATCH_FRONT_PANEL_FRAME; this image's names none of the latch's
   * bits. */
  static const uint8_t LATCH_BIT_6 = 0x40;

  installer_idle_loops = 0;
  installer_task_root = installer_psos_my_pid();
  const uint16_t sr = cpu_installer_enter_supervisor();
  installer_periodic_interrupt_enable(true);
  cpu_sr_write(sr);
  installer_kernel_running = 1;
  installer_status_init();
  installer_spoo_task_create(SPOOL_PRIORITY);
  installer_scpi_task_start();
  installer_latch_bits_write(LATCH_BIT_6, 0);

  for (;;) {
    cpu_long_increment(&installer_idle_loops);
  }
}
