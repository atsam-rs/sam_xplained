# Changelog

## Next releases

All four board crates use the published `atsam4-hal` 0.5.0. The
SAM4E, SAM4N, and SAM4S board crates move to 0.2.0 because they re-export
the updated HAL.

| Board crate | Version | Changes |
| --- | --- | --- |
| `sam4e_xplained_pro` | 0.2.0 | Update GPIO, clocks, serial, and external-memory examples for the current HAL. Port the RTIC blinky example to RTIC 2. |
| `sam4n_xplained_pro` | 0.2.0 | Update GPIO, clocks, and serial examples for the current HAL. Port the RTIC blinky example to RTIC 2. |
| `sam4s_xplained_pro` | 0.2.0 | Add the hardware-verified `qualify_io1` and `qualify_oled1` EXT1 examples. The IO1 example uses the current SPI SD driver for read-only checks. |
| `sam4l8_xplained_pro` | 0.1.0 | First package for the SAM4L8 Xplained Pro. The bring-up example uses the main HAL’s `atsam4lc8c` feature for crystal startup, LED0, and USART1. Untested on hardware. |

Applications using EEFC NOR flash through the board crates should review the
[atsam4-hal 0.5 migration notes](https://github.com/atsam-rs/atsam4-hal/blob/0.5.0/CHANGELOG.md#050).
