//! Exercise the I/O1 Xplained Pro extension on SAM4S Xplained Pro EXT1.
#![no_std]
#![no_main]

mod common;

use common::{clocks, disable_watchdog};
use cortex_m::peripheral::DWT;
use cortex_m_rt::entry;
use embedded_hal::{
    delay::DelayNs,
    digital::{InputPin, OutputPin},
    i2c::I2c,
    pwm::SetDutyCycle,
    spi::SpiBus,
};
use embedded_hal_bus::spi::ExclusiveDevice;
use embedded_hal_nb::serial::{Read, Write};
use embedded_sdmmc::{Block, BlockDevice, BlockIdx, SdCard};
use fugit::RateExtU32;
use sam4s_xplained_pro::hal::{
    self,
    adc::Adc,
    delay::Delay,
    gpio::{GpioExt, Ports},
    hal::adc::{Channel, OneShot},
    pac::ADC,
    pwm::{Clock, Config as PwmConfig, Pwm},
    spi::{BitWidth, ChipSelectActive, ChipSelectSettings, PeripheralSelectMode, SpiMaster, SpiU8},
    twi::Twi0,
    usart::{Config as UsartConfig, Usart1},
};

const TEMP_ADDRESS: u8 = 0x4f;
const EEPROM_FIRST_PAGE: u8 = 0x54;
const UART_WAIT_CYCLES: u32 = 1_200_000;

#[no_mangle]
static mut IO1_RESULTS: [u32; 14] = [0; 14];

fn report(index: usize, value: u32) {
    unsafe { core::ptr::addr_of_mut!(IO1_RESULTS[index]).write_volatile(value) };
}

fn temperature(bus: &mut impl I2c) -> Option<i32> {
    let mut raw = [0; 2];
    bus.write_read(TEMP_ADDRESS, &[0], &mut raw).ok()?;
    Some(i32::from(i16::from_be_bytes(raw)) * 1_000 / 256)
}

fn read_eeprom(bus: &mut impl I2c) -> u32 {
    let mut pages = 0;
    for page in 0..4 {
        let mut bytes = [0; 8];
        // An address byte followed by a repeated START does not program EEPROM.
        if bus
            .write_read(EEPROM_FIRST_PAGE + page, &[0], &mut bytes)
            .is_ok()
        {
            pages |= 1 << page;
        }
    }
    pages
}

fn average(adc: &mut Adc, pin: &mut impl Channel<ADC, ID = u8>) -> u32 {
    let mut sum = 0;
    for _ in 0..32 {
        let sample: u16 = nb::block!(adc.read(pin)).unwrap();
        sum += u32::from(sample);
    }
    sum / 32
}

fn uart_loopback(serial: &mut Usart1) -> bool {
    for byte in [0x00, 0x55, 0xaa, 0x81, 0xff] {
        if nb::block!(serial.write(byte)).is_err() {
            return false;
        }
        let start = DWT::cycle_count();
        loop {
            match serial.read() {
                Ok(received) if received == byte => break,
                Err(nb::Error::WouldBlock)
                    if DWT::cycle_count().wrapping_sub(start) < UART_WAIT_CYCLES => {}
                _ => return false,
            }
        }
    }
    true
}

#[entry]
fn main() -> ! {
    let p = hal::pac::Peripherals::take().unwrap();
    disable_watchdog(p.WDT);
    let mut core = cortex_m::Peripherals::take().unwrap();
    core.DCB.enable_trace();
    core.DWT.enable_cycle_counter();
    let mut clocks = clocks(p.PMC, &p.SUPC, &p.EFC0, &p.EFC1).peripheral_clocks;
    let mut delay = Delay::new(core.SYST);
    let pins = Ports::new(
        (p.PIOA, clocks.pio_a.into_enabled_clock()),
        (p.PIOB, clocks.pio_b.into_enabled_clock()),
        (p.PIOC, clocks.pio_c.into_enabled_clock()),
    )
    .split();
    let io = &p.MATRIX;

    let mut alert = pins.pa1.into_pull_up_input(io);
    let mut card_detect = pins.pa6.into_pull_up_input(io);
    let mut gpio1 = pins.pa24.into_pull_up_input(io);
    let mut gpio2 = pins.pa25.into_pull_up_input(io);
    report(3, u32::from(alert.is_high().unwrap()));
    report(
        10,
        u32::from(gpio1.is_high().unwrap()) | (u32::from(gpio2.is_high().unwrap()) << 1),
    );

    let mut sda = pins.pa3.into_floating_input(io);
    let mut scl = pins.pa4.into_floating_input(io);
    let sda_high = sda.is_high().unwrap();
    let scl_high = scl.is_high().unwrap();
    report(12, u32::from(sda_high) | (u32::from(scl_high) << 1));
    if sda_high && scl_high {
        let mut twi = Twi0::new(
            p.TWI0,
            clocks.twi_0.into_enabled_clock(),
            (
                sda.into_peripheral_function_a(io),
                scl.into_peripheral_function_a(io),
            ),
            100.kHz(),
        )
        .unwrap();
        delay.delay_ms(150);
        if let Some(millicelsius) = temperature(&mut twi) {
            report(0, 1);
            report(1, millicelsius as u32);
        }
        report(2, read_eeprom(&mut twi));
    } else {
        report(0, 2);
    }

    let mut light = pins.pa17.into_floating_input(io).into_extra_function(io);
    let mut filter = pins.pa18.into_floating_input(io).into_extra_function(io);
    let mut adc = Adc::new(p.ADC, clocks.adc.into_enabled_clock());
    adc.enable_channel(&mut light);
    adc.enable_channel(&mut filter);
    adc.autocalibration(true);
    report(4, average(&mut adc, &mut light));

    let mut pwm = Pwm::new(p.PWM, clocks.pwm.into_enabled_clock());
    let mut output = pwm
        .channels()
        .ch0
        .complementary(
            pins.pa23.into_peripheral_function_b(io),
            pins.pa19.into_peripheral_function_b(io),
            PwmConfig {
                clock: Clock::Master { prescaler: 0 },
                frequency: 30.kHz(),
                center_aligned: false,
                inverted: false,
            },
        )
        .unwrap();
    output.set_duty_cycle_percent(20).unwrap();
    output.enable();
    delay.delay_ms(5);
    report(5, average(&mut adc, &mut filter));
    output.set_duty_cycle_percent(80).unwrap();
    delay.delay_ms(5);
    report(6, average(&mut adc, &mut filter));

    let mut serial = Usart1::new(
        p.USART1,
        clocks.usart_1.into_enabled_clock(),
        (
            pins.pa21.into_peripheral_function_a(io),
            pins.pa22.into_peripheral_function_a(io),
        ),
        UsartConfig::new(115_200),
    )
    .unwrap();
    report(7, u32::from(uart_loopback(&mut serial)));

    if card_detect.is_low().unwrap() {
        report(8, 1);
        let mut cs = pins.pa11.into_push_pull_output(io);
        cs.set_high().unwrap();
        let mut spi = SpiMaster::<SpiU8>::new(
            p.SPI,
            clocks.spi.into_enabled_clock(),
            pins.pa12.into_peripheral_function_a(io),
            pins.pa13.into_peripheral_function_a(io),
            pins.pa14.into_peripheral_function_a(io),
            PeripheralSelectMode::Fixed,
            false,
            false,
            0,
        );
        spi.set_mode_fault_detection(false);
        spi.cs_setup(
            0,
            ChipSelectSettings::new(
                hal::hal::spi::MODE_0,
                ChipSelectActive::InactiveAfterEachTransfer,
                BitWidth::Width8Bit,
                400.kHz(),
                0,
                0,
            ),
        )
        .unwrap();
        spi.cs_select(0).unwrap();
        // At 60 MHz, SCBR=150 gives the 400 kHz card initialization clock.
        SpiBus::write(&mut spi, &[0xff; 10]).unwrap();
        let device = ExclusiveDevice::new_no_delay(spi, cs).unwrap();
        let card = SdCard::new(device, &mut delay);
        match card.num_blocks() {
            Ok(block_count) => {
                report(9, block_count.0);
                let mut block = [Block::new()];
                if card.read(&mut block, BlockIdx(0)).is_ok() {
                    report(8, 2);
                    let marker =
                        u16::from_le_bytes([block[0].contents[510], block[0].contents[511]]);
                    report(13, u32::from(marker));
                }
            }
            Err(embedded_sdmmc::sdcard::Error::Transport) => report(8, 3),
            Err(_) => report(8, 4),
        }
    }

    report(11, 0x600d_1001);
    loop {
        cortex_m::asm::wfi();
    }
}
