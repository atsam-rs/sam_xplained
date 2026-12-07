#!/usr/bin/env python3
"""Run read-only and fixture-based qualification on an ATSAM4SD32C via J-Link."""

import argparse
import json
import os
from pathlib import Path
import re
import select
import struct
import subprocess
import tempfile
import termios
import time
import tty


BOARD = Path(__file__).resolve().parents[1]
TARGET = "thumbv7em-none-eabi"
SRAM = 0x20000000
DATA_RAM = 0x20014000
RAM_END = 0x20028000


def number(value):
    return int(value, 0)


class Probe:
    def __init__(self, program, speed, temporary):
        self.program = program
        self.speed = speed
        self.temporary = temporary
        self.symbols = {}

    def run(self, commands):
        script = self.temporary / "commands.jlink"
        script.write_text("\n".join(["exitonerror 1", *commands, "exit", ""]))
        command = [
            self.program, "-device", "ATSAM4SD32C", "-if", "SWD",
            "-speed", str(self.speed), "-autoconnect", "1",
            "-CommanderScript", str(script),
        ]
        result = subprocess.run(
            command, text=True, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, timeout=20,
        )
        if result.returncode or re.search(r"Cannot connect|Could not connect|Error:", result.stdout, re.I):
            raise RuntimeError(result.stdout)
        return result.stdout

    def symbol(self, name):
        address = self.symbols.get(name)
        if address is None or not DATA_RAM <= address <= RAM_END - 4 or address % 4:
            raise RuntimeError(f"Invalid SRAM symbol {name}: {address!r}")
        return address

    def load(self, elf):
        binary = self.temporary / "test.bin"
        subprocess.run(["arm-none-eabi-objcopy", "-O", "binary", elf, binary], check=True)
        image = binary.read_bytes()
        sp, pc = struct.unpack_from("<II", image)
        if not (DATA_RAM < sp <= RAM_END and SRAM <= pc < DATA_RAM
                and pc & 1 and len(image) <= DATA_RAM - SRAM):
            raise RuntimeError(f"{elf.name} is not an ATSAM4SD32C SRAM image.")
        output = subprocess.check_output(["arm-none-eabi-nm", elf], text=True)
        self.symbols = {
            name: int(address, 16)
            for address, name in re.findall(r"^([0-9a-fA-F]+) \w (\S+)$", output, re.M)
        }
        self.run(["r", "h", f"loadbin {binary}, {SRAM:#x}",
                  f"wreg MSP, {sp:#x}", f"setpc {pc:#x}", "go"])

    def write_word(self, symbol, value):
        self.run(["h", f"w4 {self.symbol(symbol):#x}, {value:#x}", "go"])

    def wait_word(self, symbol, accepted, timeout=12, progress=(), errors=None):
        address = self.symbol(symbol)
        deadline = time.monotonic() + timeout
        value = None
        while time.monotonic() < deadline:
            output = self.run(["h", f"mem32 {address:#x} 1", "go"])
            match = re.search(rf"^0*{address:X}\s*=\s*([0-9A-F]{{8}})", output, re.M | re.I)
            if not match:
                raise RuntimeError(f"J-Link returned no value for {symbol}:\n{output}")
            value = int(match[1], 16)
            if value in accepted:
                return
            if value and value not in progress:
                explanation = (errors or {}).get(value, f"expected {accepted}")
                raise RuntimeError(f"{symbol} reported {value:#x}: {explanation}.")
            time.sleep(0.15)
        raise RuntimeError(f"{symbol} timed out at {value!r}; expected {accepted}.")

    def backup_sector(self, path):
        scratch = self.temporary / "original.bin"
        self.run(["h", f"savebin {scratch}, {self.symbol('SD_ORIGINAL'):#x}, 0x200", "go"])
        sector = scratch.read_bytes()
        if len(sector) != 512 or sector not in (bytes(512), bytes([0xff]) * 512):
            raise RuntimeError("The original sector backup is invalid.")
        # Create a new backup and flush it before permitting the board to write.
        with path.open("xb") as backup:
            backup.write(sector)
            backup.flush()
            os.fsync(backup.fileno())


def echo(port):
    deadline = time.monotonic() + 10
    while not port.exists() and time.monotonic() < deadline:
        time.sleep(0.1)
    fd = os.open(port, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
    settings = termios.tcgetattr(fd)
    try:
        tty.setraw(fd)
        termios.tcflush(fd, termios.TCIOFLUSH)
        for length in (1, 63, 64, 65, 127, 128, 129, 512, 4097):
            pattern = bytes((index * 37 + length) % 256 for index in range(length))
            response = bytearray()
            sent = 0
            deadline = time.monotonic() + 5
            while len(response) < length and time.monotonic() < deadline:
                readable, writable, _ = select.select(
                    [fd], [fd] if sent < length else [], [], 0.25,
                )
                if writable:
                    sent += os.write(fd, pattern[sent:])
                if readable:
                    response.extend(os.read(fd, length - len(response)))
            if response != pattern:
                raise RuntimeError(f"USB CDC echo mismatch for {length} bytes.")
    finally:
        termios.tcsetattr(fd, termios.TCSANOW, settings)
        os.close(fd)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hal-path", type=Path, help="test a local atsam4-hal checkout")
    parser.add_argument("--jlink", default="JLinkExe", help="J-Link Commander executable")
    parser.add_argument("--speed", type=int, default=4000, help="SWD speed in kHz")
    parser.add_argument("--usb", action="store_true", help="check CDC enumeration and echo")
    parser.add_argument("--usb-port", type=Path, default=Path(
        "/dev/serial/by-id/usb-1209_SAM4S_Xplained_Pro_CDC_echo-if00",
    ))
    parser.add_argument("--spi-loopback", action="store_true", help="requires the SPI jumpers")
    parser.add_argument("--analog-loopback", action="store_true", help="requires the analog jumpers")
    parser.add_argument("--twi", nargs=3, type=number, metavar=("ADDRESS", "REGISTER", "EXPECTED"))
    parser.add_argument("--rtc", action="store_true", help="temporarily set the RTC on a lab board")
    parser.add_argument("--sd", action="store_true", help="read block 0 in both SD bus widths")
    parser.add_argument("--sd-scratch-sector", type=number, help="allow a reversible SD write")
    parser.add_argument("--sd-backup", type=Path, help="new host file for the original SD sector")
    args = parser.parse_args()
    if (args.sd_scratch_sector is None) != (args.sd_backup is None):
        parser.error("--sd-scratch-sector and --sd-backup must be supplied together")
    if args.sd_scratch_sector is not None and not 2048 <= args.sd_scratch_sector < 0xffffffff:
        parser.error("SD scratch sector is out of range")
    if args.twi and not (0x08 <= args.twi[0] <= 0x77 and all(0 <= n <= 255 for n in args.twi[1:])):
        parser.error("TWI requires a 7-bit device address, an 8-bit register, and an 8-bit value")

    core = ("peripherals", "PERIPHERAL_STAGE", {10}, set(range(1, 10)))
    fixtures = [
        (args.spi_loopback, ("qualify_spi", "SPI_RESULT", {1}, set())),
        (args.analog_loopback, ("qualify_analog", "ANALOG_STAGE", {2}, {1})),
        (args.rtc, ("qualify_rtc", "RTC_RESULT", {1}, set())),
    ]
    tests = [core, *(test for enabled, test in fixtures if enabled)]
    examples = [test[0] for test in tests]
    sd = args.sd or args.sd_scratch_sector is not None
    for enabled, name in [(sd, "qualify_sd"), (args.twi, "qualify_twi"), (args.usb, "usb_cdc")]:
        if enabled:
            examples.append(name)

    cargo = ["cargo"]
    if args.hal_path:
        hal = args.hal_path.resolve()
        if not (hal / "Cargo.toml").is_file():
            parser.error("--hal-path must point to an atsam4-hal checkout")
        source = 'patch."https://github.com/atsam-rs/atsam4-hal.git".atsam4-hal.path'
        cargo.extend(["--config", f"{source}={json.dumps(str(hal))}"])

    feature_flags = "ram,usb" if args.usb else "ram"
    subprocess.run([*cargo, "build", "--release", "--target", TARGET, "--features", feature_flags,
                    *(part for example in examples for part in ("--example", example))],
                   cwd=BOARD, check=True)
    metadata = subprocess.check_output([*cargo, "metadata", "--no-deps", "--format-version", "1"],
                                       cwd=BOARD, text=True)
    example_dir = Path(json.loads(metadata)["target_directory"]) / TARGET / "release" / "examples"

    with tempfile.TemporaryDirectory(prefix="sam4s-qualify-") as directory:
        probe = Probe(args.jlink, args.speed, Path(directory))
        for name, symbol, expected, progress in tests:
            probe.load(example_dir / name)
            probe.wait_word(symbol, expected, progress=progress)
            print(f"PASS {name}", flush=True)

        if args.twi:
            address, register, expected = args.twi
            probe.load(example_dir / "qualify_twi")
            probe.write_word("TWI_COMMAND", int.from_bytes([0xa5, address, register, expected], "big"))
            probe.wait_word("TWI_RESULT", {0x103})
            print("PASS TWI0 at 100 kHz and TWI1 at 400 kHz", flush=True)

        if sd:
            probe.load(example_dir / "qualify_sd")
            probe.write_word("SD_REQUEST", (args.sd_scratch_sector or 0) + 1)
            errors = {
                0x10: "4-bit SD initialization or block read failed",
                0x11: "1-bit SD initialization or comparison failed",
                0x12: "scratch sector failed the MBR gap check",
                0x13: "scratch sector is unreadable or contains data",
                0x14: "could not restore the original bytes; retain the host backup",
                0x15: "could not verify restoration; retain the host backup",
                0x16: "test pattern verification failed; original bytes restored",
                0x17: "card-detect switch is open",
            }
            if args.sd_scratch_sector is None:
                probe.wait_word("SD_RESULT", {1}, errors=errors)
                print("PASS SD read in 1-bit and 4-bit modes", flush=True)
            else:
                probe.wait_word("SD_RESULT", {2}, errors=errors)
                probe.backup_sector(args.sd_backup)
                print(f"SD original sector saved to {args.sd_backup}", flush=True)
                probe.write_word("SD_WRITE", 0x40acbeef)
                probe.wait_word("SD_RESULT", {3}, progress={2}, errors=errors)
                print("PASS SD read, write, readback, and verified restoration", flush=True)

        if args.usb:
            probe.load(example_dir / "usb_cdc")
            echo(args.usb_port)
            print("PASS USB CDC enumeration and echo", flush=True)


if __name__ == "__main__":
    main()
