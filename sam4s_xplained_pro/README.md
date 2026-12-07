# SAM4S Xplained Pro Board Crate
Embedded Rust Board Support Crate for the Microchip/Atmel SAM4S_XPlained_Pro development board.

The board crate pins [an atsam4-hal revision](https://github.com/atsam-rs/atsam4-hal/commit/8cda1c10b4cbf2e0a55d5d772f1c3f51287f76ca) that supports GPIO chip select on NPCS0 with SPI mode-fault detection disabled.
Use the example sources with the ATSAM4SD32C and the board's target USB connector.

| Example | Board connections and expected result |
| --- | --- |
| `blinky`, `blinky_rtic` | Blink the yellow user LED. The RTIC example schedules the LED task from a SysTick monotonic. |
| `serial` | Prints through the debugger's UART1 virtual COM port at 115,200 baud. |
| `usb_cdc` | Connect the target USB port. Open the CDC serial port in raw mode. The firmware echoes each received byte, and the yellow LED lights once the host configures the device. The VID/PID is for local testing. |
| `peripherals` | Read `PERIPHERAL_STAGE` in the debugger. Stages 1–10 cover USART loopback, all four SPI master selections in variable mode with local loopback, RTC ticking, PWM, timer-triggered DAC DMA, SSC loopback, CRC, backup registers, cache, and supply. PWMH0 is on EXT1 pin 7. DAC0 is on SPARE pin 10. Stage 10 means every check passed. |
| `twi_register` | Connect an I²C target with pull-ups to EXT1/EXT2 pins 11 (SDA) and 12 (SCL). Set the address and register in the example. `TWI_STAGE` is 1 on success, with the byte in `TWI_DATA`, or 2 on error. |
| `spi_slave` | Attach a mode-0 master to EXT1 pins 15 (NPCS0), 16 (MOSI), 17 (MISO), and 18 (SCK). The slave replies with `0xa5` to the first byte and echoes the previous byte on subsequent transfers. Allow time between bytes for firmware to queue each reply. |
| `oled1_ext1` | Attach OLED1 Xplained Pro to EXT1. The display shows the pressed buttons and each of the three buttons lights its matching LED. See [the OLED1 fixture instructions](tests/README.md#oled1-xplained-pro-on-ext1). |
| `qualify_io1` | Attach the I/O1 Xplained Pro to EXT1. Check temperature and EEPROM reads, ADC light level, the PWM filter, USART1 loopback, and the optional SPI microSD card. See [the IO1 fixture instructions](tests/README.md#io1-xplained-pro-on-ext1). |
| `sd_card` | Insert an SD 2.0 card in the board's SD slot. The example reads block 0 into `SD_BLOCK` without writing to the card. `SD_STAGE` is 2 on success, 3 if initialization fails, and 4 if the read fails. |

The board connections are documented in the [Microchip SAM4S Xplained Pro user guide](https://ww1.microchip.com/downloads/en/DeviceDoc/Atmel-42075-SAM4S-Xplained-Pro_User-Guide.pdf).

## Build and run

From this directory, install the target with `rustup target add thumbv7em-none-eabi`
and build with `cargo build --release --examples --features usb`. The resulting ELFs are linked
for flash at `0x00400000`.

To preserve an existing flash image, build with
`cargo build --release --examples --features ram,usb`. Convert the chosen ELF to
a flat binary with `arm-none-eabi-objcopy -O binary`. In J-Link Commander,
select `ATSAM4SD32C` and SWD. Reset and halt the core, then load the binary
with `loadbin <path>, 0x20000000`. Read the first two little-endian words
of the binary. Use `wreg MSP, <word-0>` and `setpc <word-1>`, then `go`.
The runtime initializes the vector table at its SRAM address.

See the [hardware qualification guide](tests/README.md) for repeatable tests and fixture wiring.

## License

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the
work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.
