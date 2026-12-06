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
the same firmware and procedures. Otherwise Cargo resolves the board crate's HAL dependency from crates.io. Building the examples alone checks the API and linker configuration.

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
