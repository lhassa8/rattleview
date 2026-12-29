//! An app's timer (`App::timer`).

use std::cell::{Cell, RefCell};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer};
use rattlekit::Event;

use crate::{send, shell};

/// No app gets more ticks than about a frame has room for.
const LEAST: u32 = 16;

struct Running {
    ms: u32,
    timer: Retained<NSTimer>,
    /// Keeps macOS from slowing the app down while its window is hidden.
    activity: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

#[derive(Default)]
pub(crate) struct Clock {
    /// Checks let time pass themselves.
    stopped: bool,
    running: RefCell<Option<Running>>,
    /// Up to when the app knows how much time passed, in nanoseconds.
    told: Cell<u64>,
}

/// Goes on while the Mac sleeps, and no change of the date moves it.
fn now() -> u64 {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: fills in the time.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) };
    time.tv_sec as u64 * 1_000_000_000 + time.tv_nsec as u64
}

/// The whole milliseconds from `told` to `now`, and up to when they go. The rest
/// counts for the next tick, so that all of them add up.
fn passed(told: u64, now: u64) -> (u64, u64) {
    let ms = now.saturating_sub(told) / 1_000_000;
    (ms, told + ms * 1_000_000)
}

impl Clock {
    pub(crate) fn stopped() -> Clock {
        Clock { stopped: true, ..Clock::default() }
    }

    /// Has the timer be as the app wants it now.
    pub(crate) fn set(&self, wanted: Option<u32>) {
        if self.stopped || self.running.borrow().as_ref().map(|r| r.ms) == wanted {
            return;
        }
        if let Some(old) = self.running.take() {
            old.timer.invalidate();
            // SAFETY: the activity that `begin` gave, ended once.
            unsafe { NSProcessInfo::processInfo().endActivity(&old.activity) };
        }
        let Some(ms) = wanted else { return };
        self.told.set(now());
        let tick = RcBlock::new(|_| {
            if let Some(shell) = shell() {
                shell.clock.tick();
            }
        });
        let seconds = f64::from(ms.max(LEAST)) / 1000.0;
        // SAFETY: the block runs on this thread, the main one, whose run loop has the
        // timer. In the common modes, it also ticks while a menu is open.
        let timer = unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(seconds, true, &tick);
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
            timer
        };
        // Lets macOS do it together with other work, which saves power.
        timer.setTolerance(seconds / 10.0);
        let why = NSString::from_str("The app's timer is on");
        let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(NSActivityOptions::UserInitiatedAllowingIdleSystemSleep, &why);
        self.running.replace(Some(Running { ms, timer, activity }));
    }

    fn tick(&self) {
        let (ms, told) = passed(self.told.get(), now());
        self.told.set(told);
        send(Event::Tick { ms });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_time_is_lost_between_ticks() {
        let (mut told, mut all) = (5, 0);
        for now in [5, 1_700_004, 1_700_005, 2_900_000, 90_000_000_005] {
            let (ms, next) = passed(told, now);
            (told, all) = (next, all + ms);
        }
        assert_eq!((told, all), (90_000_000_005, 90_000));
        assert_eq!(passed(10, 5), (0, 10));
    }
}
