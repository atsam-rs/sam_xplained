//! Sets a test calendar and checks alarm matching and the RTC interrupt.
//! Run on a lab board. Restoring the old calendar rewinds the time it spent here.
#![no_std]
#![no_main]

mod common;
use common::{clocks, disable_watchdog};
use core::sync::atomic::{AtomicBool, Ordering};
use cortex_m::peripheral::NVIC;
use cortex_m_rt::entry;
use sam4s_xplained_pro::hal::{
    pac::{self, interrupt},
    rtc::{Alarm, DateTime, Rtc},
};

static ALARM_IRQ: AtomicBool = AtomicBool::new(false);

#[no_mangle]
static mut RTC_RESULT: u32 = 0;

#[interrupt]
fn RTC() {
    // This handler only disables the alarm interrupt to avoid a level-triggered
    // interrupt storm. The foreground test owns the other RTC registers.
    let regs = unsafe { &*pac::RTC::ptr() };
    unsafe { regs.idr.write_with_zero(|w| w.bits(2)) };
    ALARM_IRQ.store(true, Ordering::Relaxed);
}

#[entry]
fn main() -> ! {
    let p = pac::Peripherals::take().unwrap();
    disable_watchdog(p.WDT);
    let _clocks = clocks(p.PMC, &p.SUPC, &p.EFC0, &p.EFC1);
    let saved_time_alarm = p.RTC.timalr.read().bits();
    let saved_date_alarm = p.RTC.calalr.read().bits();
    let alarm_irq_enabled = p.RTC.imr.read().bits() & 2 != 0;
    let mut rtc = Rtc::new(p.RTC);
    let saved = rtc.now().unwrap();
    let date = DateTime {
        year: 2024,
        month: 2,
        day: 29,
        weekday: 4,
        hour: 12,
        minute: 34,
        second: 10,
    };

    rtc.set_alarm_interrupt(false);
    let passed = (|| {
        rtc.set(date).ok()?;
        let actual = rtc.now().ok()?;
        if actual.year != 2024
            || actual.month != 2
            || actual.day != 29
            || actual.hour != 12
            || actual.minute != 34
        {
            return None;
        }
        rtc.set_alarm(Alarm {
            second: Some(13),
            ..Alarm::default()
        })
        .ok()?;
        unsafe { NVIC::unmask(pac::Interrupt::RTC) };
        rtc.set_alarm_interrupt(true);
        while !ALARM_IRQ.load(Ordering::Relaxed) {
            let now = rtc.now().ok()?;
            if now.second > 15 {
                return None;
            }
        }
        rtc.alarm_pending().then_some(())
    })();

    NVIC::mask(pac::Interrupt::RTC);
    rtc.set_alarm_interrupt(false);
    let restored = rtc.set(saved).is_ok();
    rtc.clear_alarm();
    let rtc = rtc.release();
    rtc.timalr
        .modify(|r, w| unsafe { w.bits(r.bits() & !0x0080_8080) });
    rtc.calalr
        .modify(|r, w| unsafe { w.bits(r.bits() & !0x8080_0000) });
    rtc.timalr
        .write(|w| unsafe { w.bits(saved_time_alarm & !0x0080_8080) });
    rtc.calalr
        .write(|w| unsafe { w.bits(saved_date_alarm & !0x8080_0000) });
    rtc.timalr.write(|w| unsafe { w.bits(saved_time_alarm) });
    rtc.calalr.write(|w| unsafe { w.bits(saved_date_alarm) });
    if alarm_irq_enabled {
        unsafe { rtc.ier.write_with_zero(|w| w.bits(2)) };
    }
    let result = if !restored {
        3
    } else if passed.is_some() {
        1
    } else {
        2
    };
    unsafe { core::ptr::addr_of_mut!(RTC_RESULT).write_volatile(result) };
    loop {
        cortex_m::asm::wfi();
    }
}
