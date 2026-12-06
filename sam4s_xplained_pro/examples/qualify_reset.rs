//! Software reset and RTC wake from Backup mode. Use a dedicated lab board.
#![no_std]
#![no_main]

mod common;
use common::{clocks, disable_watchdog};
use cortex_m_rt::entry;
use sam4s_xplained_pro::hal::{
    backup::BackupRegisters,
    pac,
    reset::{Cause, ResetController},
    rtc::{Alarm, Rtc},
    supply::SupplyController,
};

const SOFTWARE_RESET: u32 = 0x5344_5301;
const BACKUP_WAKE: u32 = 0x5344_5302;
const PASS: u32 = 0x5344_5303;
const FAILED: u32 = 0x5344_53ff;

#[entry]
fn main() -> ! {
    let p = pac::Peripherals::take().unwrap();
    disable_watchdog(p.WDT);
    let _clocks = clocks(p.PMC, &p.SUPC, &p.EFC0, &p.EFC1);
    let mut backup = BackupRegisters::new(p.GPBR);
    let mut reset = ResetController::new(p.RSTC);
    let cause = reset.status().cause;

    match backup.read(7).unwrap() {
        0 => {
            assert!(backup.write(7, SOFTWARE_RESET));
            reset.reset();
        }
        SOFTWARE_RESET if cause == Cause::Software => {
            let mut rtc = Rtc::new(p.RTC);
            let second = (rtc.now().unwrap().second + 5) % 60;
            rtc.set_alarm(Alarm {
                second: Some(second),
                ..Alarm::default()
            })
            .unwrap();
            let mut supply = SupplyController::new(p.SUPC);
            supply.set_alarm_wakeup(true, false);
            assert!(backup.write(7, BACKUP_WAKE));
            let mut core = cortex_m::Peripherals::take().unwrap();
            supply.enter_backup(&mut core.SCB);
        }
        BACKUP_WAKE if cause == Cause::BackupWakeup => {
            let mut rtc = Rtc::new(p.RTC);
            rtc.set_alarm(Alarm::default()).unwrap();
            rtc.clear_alarm();
            SupplyController::new(p.SUPC).set_alarm_wakeup(false, false);
            assert!(backup.write(7, PASS));
        }
        PASS => {}
        _ => assert!(backup.write(7, FAILED)),
    }
    loop {
        cortex_m::asm::wfi();
    }
}
