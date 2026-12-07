# SAM4S Xplained Pro hardware qualification

Use a SAM4S Xplained Pro with an ATSAM4SD32C, a J-Link probe on SWD, the
`thumbv7em-none-eabi` Rust target, GNU Arm `objcopy` and `nm`, and Python 3
on Linux. Connect the board's **target USB** port for CDC and insert a lab SD
card for SD checks. The runner loads tests into SRAM over J-Link and reports
a failing stage as an error exit.

From the board crate directory, run the checks that require only the board,
debugger, USB, and a card.

```sh
python3 tests/qualify.py --usb --sd
```

Use `--hal-path /path/to/atsam4-hal` to qualify a candidate HAL checkout with
the same firmware and procedures. Otherwise Cargo resolves the board crate’s HAL dependency from crates.io. Building the examples alone checks the API and linker configuration.

```sh
cargo build --release --examples --features usb
cargo build --release --examples --features ram,usb
```

## What each test checks

| Option or firmware | Checks |
| --- | --- |
| Default `peripherals` test | USART1 and SSC internal loopback, SPI master variable mode on all four direct selects, RTC ticking, PWM enable and buffered duty update, timer-triggered DAC PDC completion, CRC against a software reference, device ID, reset status, backup register write and restore, cache control, and supply wake configuration |
| `--usb` | CDC enumeration and byte-for-byte echo from one byte through 4,097 bytes, including transfers around the 64-byte endpoint packet boundary |
| `--sd` | SD initialization and identical block 0 reads in 1-bit and 4-bit modes |
| `--sd-scratch-sector LBA --sd-backup FILE` | SD read checks plus a 4-bit write and readback, followed by restoring the original sector and verifying it after reinitialization |
| `--spi-loopback` | Physical SPI slave receive and transmit in mode 0. The GPIO master checks a first response of `0xA5` and then verifies the previous byte is echoed |
| `--twi ADDRESS REGISTER EXPECTED` | A known register read on TWI0 at 100 kHz and TWI1 at 400 kHz, each using the controller's repeated START path |
| `--analog-loopback` | Physical PWM frequency and high/low duty using both shared clocks, a buffered 25% to 60% update, and DAC0 versus DAC1 using the analog comparator |
| `--rtc` | Leap-day calendar programming and readback, alarm matching, and delivery of the RTC interrupt. This temporarily changes the lab board's RTC and restores the old calendar and alarm configuration |
| `qualify_reset` | Software reset cause, retention of the GPBR test marker, and RTC-triggered Backup-mode wake. See the dedicated-board procedure below |

The tests exercise representative configurations. Add a fixture or a focused
case for changes involving other transfer modes, package pinouts, interrupts,
or board variants.

## Fixture wiring

Always check the header numbers and remove conflicting extension boards.
The MCU and any external target need a common ground and 3.3 V-compatible
signals. [SAM4S Xplained Pro user guide](https://ww1.microchip.com/downloads/en/DeviceDoc/Atmel-42075-SAM4S-Xplained-Pro_User-Guide.pdf)

| Test | Connections |
| --- | --- |
| SPI | EXT1 pin 5 to pin 18 for SCK, pin 6 to pin 15 for CS, pin 14 to pin 16 for MOSI, and pin 13 to pin 17 for MISO |
| TWI | Tie EXT1 pin 11 to EXT3 pin 11 and the target SDA. Tie EXT1 pin 12 to EXT3 pin 12 and the target SCL. Use pull-ups to 3.3 V and a target capable of 400 kHz with a known one-byte register value |
| Analog and PWM | EXT1 pin 7 to EXT3 pin 5 for PWMH0, EXT1 pin 8 to EXT3 pin 6 for PWML0, and SPARE pin 10 to EXT1 pin 3 for DAC0 to AD0 |

For example, with fixtures installed and an I²C device that reports `0x42` at
address `0x50`, register `0x00`, run the following command.

```sh
python3 tests/qualify.py --usb --sd --spi-loopback --analog-loopback \
  --twi 0x50 0x00 0x42
```

Use an I²C analyzer to inspect the START, repeated START, and ACK bits when
qualifying bus timing or an I²C protocol change. A Beagle 12 connected between
the board's target USB port and host can capture USB enumeration and data.

### IO1 Xplained Pro on EXT1

Plug IO1 into EXT1 and remove existing loopback wiring or extension boards
that use the same pins. Leave the UART loopback jumper installed on IO1
and insert a microSD card in IO1 if checking SPI. The IO1 card slot uses
SPI independently of the motherboard’s native SD slot. The IO1 schematic
has address straps but uses bus-side pull-ups for TWI. If pull-ups are
needed, connect one 4.7 kΩ resistor from EXT2 pin 11 to EXT2 pin 20 and
another from EXT2 pin 12 to EXT2 pin 20. EXT2 shares the 3.3 V TWI0 bus
with EXT1. [IO1 user guide and schematic](https://www.microchip.com/en-us/development-tool/atio1-xpro)
[Motherboard EXT1 and EXT2 pinout](https://onlinedocs.microchip.com/oxy/GUID-93FB6B89-BAAC-4787-B2DF-8B196201F396-en-US-1.1.1/GUID-937F6029-DB13-4F04-80B9-14B8B5EE30E2.html)

Build `cargo build --release --features ram --example qualify_io1` and
load the ELF into SRAM using the [board instructions](../README.md#build-and-run).
Allow up to five seconds, then inspect the 14 words at `IO1_RESULTS`
with the debugger. Find the address with
`arm-none-eabi-nm target/thumbv7em-none-eabi/release/examples/qualify_io1`.

| Word | Result |
| --- | --- |
| 0, 1 | Temperature read status and signed milli-°C. Status 1 means read, 0 means the transfer failed, and 2 means SDA or SCL was low before starting |
| 2 | EEPROM page-read mask. All four pages should give `0x0f` with the default A2 strap |
| 3 | Temperature ALERT pin level |
| 4 | Mean light-sensor ADC count |
| 5, 6 | Filter output ADC counts at 20% and 80% PWM. The complementary low output feeds the filter, so word 5 should be higher than word 6. The active-low LED shares the PWM channel |
| 7 | USART1 loopback result. 1 means the test pattern was echoed through the jumper |
| 8, 9 | microSD status and reported block count. Status 0 means absent, 1 means detected but block 0 could not be read, 2 means read, 3 means an SPI transport error, and 4 means card initialization or capacity failed |
| 10 | Spare GPIO input levels in bits 0 and 1 |
| 11 | Completion marker `0x600d1001` |
| 12 | Idle SDA and SCL in bits 0 and 1. Both should be high |
| 13 | Optional boot-sector signature from block 0. A conventional MBR ends in `0xaa55` |

GPIO inputs are sampled, and the example reads the EEPROM and SD card
without writing persistent data.

### OLED1 Xplained Pro on EXT1

Attach OLED1 directly to EXT1 in place of other extensions and loopback
wiring. Build `cargo build --release --features ram --example qualify_oled1`
and load the ELF using the [board instructions](../README.md#build-and-run).
The SSD1306 displays `OLED1 on EXT1`. Press each button in turn. The
matching LED should light while held, and the corresponding number
should appear on the display. The example enables internal pull-ups for
the active-low buttons. [OLED1 pinout](https://onlinedocs.microchip.com/oxy/GUID-26DC66D4-2EF7-4C54-8D2D-2A29BED57CAB-en-US-2/GUID-4AEF0FF0-9E97-4FCB-8565-668D17B30006.html)
[SAM4S EXT1 pinout](https://onlinedocs.microchip.com/oxy/GUID-93FB6B89-BAAC-4787-B2DF-8B196201F396-en-US-1.1.1/GUID-937F6029-DB13-4F04-80B9-14B8B5EE30E2.html)

| Function | EXT1 pin and SAM4S signal |
| --- | --- |
| Display D/C and reset | Pin 5 PA24 and pin 10 PA6 |
| Display chip select, MOSI, and SCK | Pin 15 PA11, pin 16 PA13, and pin 18 PA14 |
| Buttons 1, 2, and 3 | Pin 9 PA1, pin 3 PA17, and pin 4 PA18 |
| LEDs 1, 2, and 3 | Pin 7 PA23, pin 8 PA19, and pin 6 PA25 |

`OLED1_STAGE` reaches 3 after initialization and the first screen update.
`OLED1_BUTTONS_SEEN` latches one bit per sampled button and should read
`0x7` after all three have been pressed. The OLED has no SPI readback, so
verify the display and LEDs visually.

### SD write check

Select a scratch sector before the first partition of an MBR-formatted lab
card. The firmware accepts only sectors at or above LBA 2048 that contain
uniform `00` or `FF` bytes. It exports the original 512 bytes to a new host
file before the host triggers the write. Keep the backup until restoration
is verified. If the board loses power during the write, the backup file holds
the bytes needed to restore that sector.

```sh
python3 tests/qualify.py --sd-scratch-sector 4096 --sd-backup /tmp/sam4s-sector-4096.bin
```

### Software reset and Backup-mode wake

Use a dedicated lab board because this test requires a flash build that runs
again after reset. Build `cargo build --release --example qualify_reset`,
program that ELF using the board's flash workflow, and set GPBR7 at
`0x400E14AC` to zero before resetting. The test issues a software reset,
arms a short RTC alarm, and enters Backup mode. After wake, read GPBR7.
`0x53445303` means both reset causes matched and the marker survived.
`0x534453ff` indicates failure. The test uses GPBR7 and the RTC alarm.
