//! Read-only SD checks and an opt-in reversible write to a blank scratch sector.
#![no_std]
#![no_main]

mod common;
use common::{clocks, disable_watchdog};
use cortex_m_rt::entry;
use embedded_hal::digital::InputPin;
use sam4s_xplained_pro::hal::{
    gpio::{GpioExt, Ports},
    hsmci::{Block, Hsmci, Pins},
};

#[no_mangle]
static mut SD_REQUEST: u32 = 0;
#[no_mangle]
static mut SD_WRITE: u32 = 0;
#[no_mangle]
static mut SD_RESULT: u32 = 0;
#[no_mangle]
static mut SD_ORIGINAL: Block = [0; 512];

fn result(value: u32) {
    unsafe { core::ptr::addr_of_mut!(SD_RESULT).write_volatile(value) };
}

#[entry]
fn main() -> ! {
    let p = sam4s_xplained_pro::hal::pac::Peripherals::take().unwrap();
    disable_watchdog(p.WDT);
    let mut clocks = clocks(p.PMC, &p.SUPC, &p.EFC0, &p.EFC1).peripheral_clocks;
    let pins = Ports::new(
        (p.PIOA, clocks.pio_a.into_enabled_clock()),
        (p.PIOB, clocks.pio_b.into_enabled_clock()),
        (p.PIOC, clocks.pio_c.into_enabled_clock()),
    )
    .split();
    let io = &p.MATRIX;
    let mut card_detect = pins.pc12.into_pull_up_input(io);
    if card_detect.is_high().unwrap() {
        finish(0x17);
    }
    let request = loop {
        let request = unsafe { core::ptr::addr_of!(SD_REQUEST).read_volatile() };
        if request != 0 {
            break request;
        }
    };
    let mut sd = Hsmci::new(
        p.HSMCI,
        clocks.hsmci.into_enabled_clock(),
        Pins {
            clock: pins.pa29.into_peripheral_function_c(io),
            command: pins.pa28.into_peripheral_function_c(io),
            data0: pins.pa30.into_peripheral_function_c(io),
            extra_data: Some((
                pins.pa31.into_peripheral_function_c(io),
                pins.pa26.into_peripheral_function_c(io),
                pins.pa27.into_peripheral_function_c(io),
            )),
        },
    );
    let mut mbr = [0; 512];
    if sd.initialize().is_err() || sd.read_block(0, &mut mbr).is_err() {
        finish(0x10);
    }
    let (peripheral, mut pins) = sd.release();
    let extra_data = pins.extra_data.take();
    let mut sd = Hsmci::new(peripheral, clocks.hsmci.into_enabled_clock(), pins);
    let mut readback = [0; 512];
    if sd.initialize().is_err() || sd.read_block(0, &mut readback).is_err() || mbr != readback {
        finish(0x11);
    }
    // 1 means read-only. Larger requests encode the scratch sector + 1.
    let sector = request - 1;
    if sector == 0 {
        finish(1);
    }

    // Restrict writes to the gap before the first partition on an MBR card.
    // A GPT protective MBR, a volume without an MBR, and an occupied sector
    // are all rejected before issuing a write.
    if mbr[510..] != [0x55, 0xaa] {
        finish(0x12);
    }
    let first_partition = mbr[446..510]
        .as_chunks::<16>()
        .0
        .iter()
        .filter(|entry| entry[4] != 0)
        .map(|entry| {
            if entry[4] == 0xee || !matches!(entry[0], 0 | 0x80) {
                finish(0x12);
            }
            u32::from_le_bytes(entry[8..12].try_into().unwrap())
        })
        .min();
    if !first_partition.is_some_and(|start| sector >= 2048 && sector < start) {
        finish(0x12);
    }

    let (peripheral, mut pins) = sd.release();
    pins.extra_data = extra_data;
    let mut sd = Hsmci::new(peripheral, clocks.hsmci.into_enabled_clock(), pins);
    let mut original = [0; 512];
    if sd.initialize().is_err()
        || sd.read_block(sector, &mut original).is_err()
        || !matches!(original[0], 0x00 | 0xff)
        || original.iter().any(|&byte| byte != original[0])
    {
        finish(0x13);
    }
    unsafe { core::ptr::addr_of_mut!(SD_ORIGINAL).write_volatile(original) };
    result(2);
    while unsafe { core::ptr::addr_of!(SD_WRITE).read_volatile() } != 0x40ac_beef {}

    let mut pattern = [0; 512];
    for (index, byte) in pattern.iter_mut().enumerate() {
        *byte = (index as u8).wrapping_mul(37) ^ if index < 256 { 0xa5 } else { 0x5a };
    }
    let passed = sd.write_block(sector, &pattern).is_ok()
        && sd.read_block(sector, &mut readback).is_ok()
        && readback == pattern;
    // Reinitialize even after a failed write or read. Still try to restore.
    if sd.initialize().is_err() || sd.write_block(sector, &original).is_err() {
        finish(0x14);
    }
    if sd.initialize().is_err()
        || sd.read_block(sector, &mut readback).is_err()
        || readback != original
    {
        finish(0x15);
    }
    finish(if passed { 3 } else { 0x16 });
}

fn finish(value: u32) -> ! {
    result(value);
    loop {
        cortex_m::asm::wfi();
    }
}
