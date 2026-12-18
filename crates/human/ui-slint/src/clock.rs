// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A message's time as the views show it (design/2026-10-16-android-look.md
//! section 5.2): always the local time the message reached this app
//! (`local_at`), never the time a sender asserts, in the platform's zone
//! and its 12- or 24-hour setting. The calendar is ui-model's
//! [`local_time`]; the words are labels.rs's (ux-designer-01's ruling,
//! REPLY 01a14817: English through the label table, the phone's 12/24-hour
//! setting, other locales with the localisation contract).

use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Datelike as _, Local, Offset as _, TimeZone as _};
use interweave_human_ui_model::{Day, LocalTime, UiText, fill, local_time, placeholder_en};

/// Where the time comes from: the system's clock and zone, or a test's.
pub(crate) struct Clock {
    now: Box<dyn Fn() -> u64>,
    offset: Box<dyn Fn(u64) -> i32>,
    /// The platform's 12- or 24-hour setting; 24 until it says.
    pub(crate) hour24: bool,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            now: Box::new(system_now_ms),
            offset: Box::new(local_offset),
            hour24: true,
        }
    }
}

impl Clock {
    /// A clock that reads `now` and the zone `offset`, for a test or a
    /// root that pins them.
    pub(crate) fn new(
        now: impl Fn() -> u64 + 'static,
        offset: impl Fn(u64) -> i32 + 'static,
    ) -> Self {
        Self {
            now: Box::new(now),
            offset: Box::new(offset),
            hour24: true,
        }
    }

    /// Unix milliseconds now.
    pub(crate) fn now_ms(&self) -> u64 {
        (self.now)()
    }

    /// `at_ms` in the local zone, seen from now.
    pub(crate) fn local(&self, at_ms: u64) -> LocalTime {
        local_time(at_ms, self.now_ms(), &*self.offset)
    }

    /// The list's time for a message at `at_ms`: its clock time today,
    /// `Yesterday`, else the short date (`row_date`), the last week's
    /// days included (look spec section 5.2).
    ///
    /// The row's time column wraps at a space once it reaches its cap (a
    /// third of the row's text), so a time of day is drawn `unbroken`:
    /// "1:05 PM" never splits, while a date wraps between its words
    /// (`a_row_time_of_day_never_breaks_and_a_date_may`; drawn, look.rs
    /// `a_time_piece_wider_than_the_cap_keeps_its_width_on_one_line`).
    pub(crate) fn list_time(&self, at_ms: u64) -> String {
        let local = self.local(at_ms);
        match local.day {
            Day::Today => unbroken(&clock_text(local.hour, local.minute, self.hour24)),
            day => near_day(day).map_or_else(|| self.row_date(at_ms), |word| unbroken(&word)),
        }
    }

    /// The date of `at_ms` in the local zone as a list row draws it
    /// (`DateRowThisYear`, `DateRowOtherYear`): "Sat 17 Oct", the year
    /// only outside the current one, decided against today's local date
    /// and not by how many days ago it was
    /// (`a_row_date_names_its_year_only_outside_this_one`).
    pub(crate) fn row_date(&self, at_ms: u64) -> String {
        const WEEKDAYS: [UiText; 7] = [
            UiText::MondayShort,
            UiText::TuesdayShort,
            UiText::WednesdayShort,
            UiText::ThursdayShort,
            UiText::FridayShort,
            UiText::SaturdayShort,
            UiText::SundayShort,
        ];
        let (Some(date), Some(today)) = (self.local_date(at_ms), self.local_date(self.now_ms()))
        else {
            return String::new();
        };
        let template = if date.year() == today.year() {
            UiText::DateRowThisYear
        } else {
            UiText::DateRowOtherYear
        };
        let weekday = WEEKDAYS[weekday0(date)];
        fill(
            placeholder_en::text(template),
            &[
                ("weekday", placeholder_en::text(weekday)),
                ("day", &date.day().to_string()),
                ("month", placeholder_en::text(SHORT_MONTHS[month0(date)])),
                ("year", &date.year().to_string()),
            ],
        )
    }

    /// The day separator above a message, card or entry at `at_ms` that
    /// begins a new local day (look spec section 6): `Today`, `Yesterday`,
    /// else the whole date, `DateFull`, never a weekday alone
    /// (`a_separator_before_yesterday_is_the_whole_date`).
    pub(crate) fn separator(&self, at_ms: u64) -> String {
        near_day(self.local(at_ms).day)
            .map_or_else(|| self.full_date(at_ms), |word| unbroken(&word))
    }

    /// The calendar date of `ms` in the local zone.
    fn local_date(&self, ms: u64) -> Option<chrono::NaiveDate> {
        let secs = i64::try_from(ms / 1000).unwrap_or(i64::MAX / 2) + i64::from((self.offset)(ms));
        chrono::DateTime::from_timestamp(secs, 0).map(|t| t.date_naive())
    }

    /// The list's time for a message at `at_ms` as it is read aloud (look
    /// spec section 9, `ConversationDescription`): its clock time today,
    /// `Yesterday`, else the whole date (`full_date`), not the short form
    /// the row draws, whose short words and missing year this year are
    /// for the eye (`a_said_list_time_is_the_whole_date_before_yesterday`).
    pub(crate) fn said_list_time(&self, at_ms: u64) -> String {
        let local = self.local(at_ms);
        match local.day {
            Day::Today => clock_text(local.hour, local.minute, self.hour24),
            day => near_day(day).unwrap_or_else(|| self.full_date(at_ms)),
        }
    }

    /// The date of `at_ms` in the local zone as `DateFull` reads it:
    /// "Saturday, 17 October 2026", the year in every year. Also what a
    /// contact card's `{date}` takes, today's included (ux-designer-01's
    /// ruling, REPLY 01a285c8): never the list's relative day, which
    /// would read "on Today" and go stale at midnight
    /// (`a_date_is_the_calendar_date_today_and_every_day`).
    pub(crate) fn full_date(&self, at_ms: u64) -> String {
        const MONTHS: [UiText; 12] = [
            UiText::JanuaryFull,
            UiText::FebruaryFull,
            UiText::MarchFull,
            UiText::AprilFull,
            UiText::MayFull,
            UiText::JuneFull,
            UiText::JulyFull,
            UiText::AugustFull,
            UiText::SeptemberFull,
            UiText::OctoberFull,
            UiText::NovemberFull,
            UiText::DecemberFull,
        ];
        const WEEKDAYS: [UiText; 7] = [
            UiText::Monday,
            UiText::Tuesday,
            UiText::Wednesday,
            UiText::Thursday,
            UiText::Friday,
            UiText::Saturday,
            UiText::Sunday,
        ];
        let Some(date) = self.local_date(at_ms) else {
            return String::new();
        };
        let weekday = placeholder_en::text(WEEKDAYS[weekday0(date)]);
        let month = MONTHS[month0(date)];
        fill(
            placeholder_en::text(UiText::DateFull),
            &[
                ("weekday", weekday),
                ("day", &date.day().to_string()),
                ("month", placeholder_en::text(month)),
                ("year", &date.year().to_string()),
            ],
        )
    }

    /// The clock time of `at_ms` in the local zone, in the platform's
    /// hour setting.
    pub(crate) fn time_text(&self, at_ms: u64) -> String {
        let local = self.local(at_ms);
        clock_text(local.hour, local.minute, self.hour24)
    }

    /// When the day the list's times are reckoned from next changes, in
    /// Unix milliseconds: the next local midnight, when "01:18" becomes
    /// "Yesterday". Found in the zone's offset AT that midnight, not now's,
    /// so a daylight saving change during the day does not put it an hour
    /// off. At least a second ahead.
    pub(crate) fn next_day_ms(&self) -> u64 {
        const DAY_SECS: i64 = 86_400;
        let now = self.now_ms();
        let offset = |ms: i64| i64::from((self.offset)(u64::try_from(ms).unwrap_or(0)));
        let now_secs = i64::try_from(now / 1000).unwrap_or(i64::MAX / 2);
        let today = (now_secs + offset(now_secs * 1000)).div_euclid(DAY_SECS);
        let midnight = (today + 1) * DAY_SECS;
        // First guess in now's offset, then corrected by the offset in
        // force at that guess. Where the clocks jump over midnight, the
        // corrected instant is still the old day, an hour before the
        // change: then the new day begins at the change, which is the guess.
        let guess = midnight - offset(now_secs * 1000);
        let corrected = midnight - offset(guess * 1000);
        let on_next_day = |at: i64| (at + offset(at * 1000)).div_euclid(DAY_SECS) > today;
        let at = if on_next_day(corrected) {
            corrected
        } else {
            guess
        };
        u64::try_from(at.saturating_mul(1000))
            .unwrap_or(u64::MAX)
            .max(now.saturating_add(1_000))
    }
}

/// The months' short names, January first.
const SHORT_MONTHS: [UiText; 12] = [
    UiText::January,
    UiText::February,
    UiText::March,
    UiText::April,
    UiText::May,
    UiText::June,
    UiText::July,
    UiText::August,
    UiText::September,
    UiText::October,
    UiText::November,
    UiText::December,
];

/// The month of `date`, 0 to 11.
fn month0(date: chrono::NaiveDate) -> usize {
    usize::try_from(date.month0()).unwrap_or(0).min(11)
}

/// The weekday of `date`, Monday 0 to Sunday 6.
fn weekday0(date: chrono::NaiveDate) -> usize {
    usize::try_from(date.weekday().num_days_from_monday())
        .unwrap_or(0)
        .min(6)
}

/// The system's clock, in Unix milliseconds.
fn system_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The local zone's offset from UTC at `at_ms`, in seconds: the system's
/// zone, read from the platform's tzdata on Android.
fn local_offset(at_ms: u64) -> i32 {
    i64::try_from(at_ms)
        .ok()
        .and_then(|ms| Local.timestamp_millis_opt(ms).single())
        .map_or(0, |t| t.offset().fix().local_minus_utc())
}

/// A clock time, in the 24- or the 12-hour form.
pub(crate) fn clock_text(hour: u8, minute: u8, hour24: bool) -> String {
    let minute = format!("{minute:02}");
    if hour24 {
        fill(
            placeholder_en::text(UiText::Time24),
            &[("hour", &format!("{hour:02}")), ("minute", &minute)],
        )
    } else {
        let template = if hour < 12 {
            UiText::TimeAm
        } else {
            UiText::TimePm
        };
        let twelve = match hour % 12 {
            0 => 12,
            h => h,
        };
        fill(
            placeholder_en::text(template),
            &[("hour", &twelve.to_string()), ("minute", &minute)],
        )
    }
}

/// The words for a day that has them, `Today` or `Yesterday`, as a
/// separator, the list and the reader say them, with plain spaces: where
/// one is drawn its caller makes it `unbroken`, and what is read aloud
/// keeps them; `None` for an earlier day, which is a date
/// (`Clock::row_date`, `Clock::full_date`) and never a weekday's name
/// alone.
pub(crate) fn near_day(day: Day) -> Option<String> {
    match day {
        Day::Today => Some(placeholder_en::text(UiText::Today).to_owned()),
        Day::Yesterday => Some(placeholder_en::text(UiText::Yesterday).to_owned()),
        Day::Weekday(_) | Day::Date { .. } => None,
    }
}

/// A filled time of day, `Today` or `Yesterday` laid out as one unit
/// (look note section 9): each U+0020 inside it becomes a no-break space,
/// before it goes into the line that holds it, so the line may wrap
/// around it but never through it. Any other space a translation gives
/// is kept, and a date is never passed here, since it may break between
/// its words (`unbroken_holds_only_its_own_spaces`).
pub(crate) fn unbroken(text: &str) -> String {
    text.replace(' ', "\u{a0}")
}

#[cfg(test)]
mod tests {
    use interweave_human_ui_model::{Day, Weekday};

    use super::{Clock, clock_text, near_day};

    #[test]
    fn a_clock_time_follows_the_hour_setting() {
        assert_eq!(clock_text(1, 18, true), "01:18");
        assert_eq!(clock_text(13, 5, true), "13:05");
        assert_eq!(clock_text(1, 18, false), "1:18 AM");
        assert_eq!(clock_text(0, 5, false), "12:05 AM");
        assert_eq!(clock_text(12, 30, false), "12:30 PM");
        assert_eq!(clock_text(13, 5, false), "1:05 PM");
        assert_eq!(clock_text(23, 59, false), "11:59 PM");
    }

    // A card's `{date}` is `full_date` whatever the day: today's is a
    // date, not "Today" or a clock time, and the year shows in every
    // year. Mutation: `full_date` through `separator`.
    #[test]
    fn a_date_is_the_calendar_date_today_and_every_day() {
        // 2026-10-24 12:00 UTC, at offset zero.
        const NOW: u64 = 1_792_843_200_000;
        let clock = Clock::new(|| NOW, |_| 0);
        assert_eq!(clock.full_date(NOW), "Saturday, 24 October 2026");
        assert_eq!(clock.full_date(NOW - 86_400_000), "Friday, 23 October 2026");
        assert_eq!(clock.time_text(NOW), "12:00");
        // An offset that crosses midnight moves the date with it.
        let east = Clock::new(|| NOW, |_| 13 * 3600);
        assert_eq!(east.full_date(NOW), "Sunday, 25 October 2026");
    }

    // A row's time read aloud: the clock time today and "Yesterday" as the
    // row draws them; any earlier day whole, weekday and year included,
    // where the row draws the short date. Mutations: `said_list_time`
    // through `row_date`; `full_date` without its year.
    #[test]
    fn a_said_list_time_is_the_whole_date_before_yesterday() {
        // 2026-10-24 12:00 UTC, a Saturday, at offset zero.
        const NOW: u64 = 1_792_843_200_000;
        const DAY: u64 = 86_400_000;
        let clock = Clock::new(|| NOW, |_| 0);
        assert_eq!(clock.said_list_time(NOW), "12:00");
        assert_eq!(clock.said_list_time(NOW - DAY), "Yesterday");
        assert_eq!(clock.list_time(NOW - 2 * DAY), "Thu 22 Oct", "control");
        assert_eq!(
            clock.said_list_time(NOW - 2 * DAY),
            "Thursday, 22 October 2026"
        );
        assert_eq!(clock.list_time(NOW - 30 * DAY), "Thu 24 Sep", "control");
        assert_eq!(
            clock.said_list_time(NOW - 30 * DAY),
            "Thursday, 24 September 2026"
        );
        assert_eq!(
            clock.said_list_time(NOW - 365 * DAY),
            "Friday, 24 October 2025"
        );
        assert_eq!(clock.full_date(NOW - 160 * DAY), "Sunday, 17 May 2026");
    }

    // A row's time of day is one unbreakable run, so the capped column
    // never puts "PM" under "1:05"; a date keeps its plain spaces to wrap
    // at. Mutation: `list_time`'s Today arm without `unbroken`.
    #[test]
    fn a_row_time_of_day_never_breaks_and_a_date_may() {
        const DAY: u64 = 86_400_000;
        // 2026-10-24 13:05 UTC.
        const NOW: u64 = 1_792_843_200_000 + 3_900_000;
        let mut clock = Clock::new(|| NOW, |_| 0);
        clock.hour24 = false;
        assert_eq!(clock.list_time(NOW), "1:05\u{a0}PM");
        assert_eq!(clock.time_text(NOW), "1:05 PM", "control: elsewhere plain");
        assert_eq!(clock.list_time(NOW - 372 * DAY), "Fri 17 Oct 2025");
    }

    // A time of day keeps every ASCII space as a no-break one, and only
    // those: a narrow no-break space a translation typed stays as it is.
    // Mutation: `unbroken` returning its text unchanged.
    #[test]
    fn unbroken_holds_only_its_own_spaces() {
        assert_eq!(super::unbroken("1:05 PM"), "1:05\u{a0}PM");
        assert_eq!(super::unbroken("1:05\u{202f}PM"), "1:05\u{202f}PM");
        assert_eq!(super::unbroken("Yesterday"), "Yesterday");
    }

    #[test]
    fn only_today_and_yesterday_have_words_of_their_own() {
        assert_eq!(near_day(Day::Today).as_deref(), Some("Today"));
        assert_eq!(near_day(Day::Yesterday).as_deref(), Some("Yesterday"));
        assert_eq!(near_day(Day::Weekday(Weekday::Thursday)), None);
    }

    #[test]
    fn the_list_shows_todays_clock_time_yesterday_and_a_date() {
        const DAY: u64 = 86_400_000;
        // 2026-10-17 14:30 UTC.
        let now = 20_743 * DAY + 14 * 3_600_000 + 30 * 60_000;
        let clock = Clock::new(move || now, |_| 0);
        assert_eq!(clock.list_time(now - 13 * 3_600_000 - 12 * 60_000), "01:18");
        assert_eq!(clock.list_time(now - DAY), "Yesterday");
        assert_eq!(clock.list_time(now - 2 * DAY), "Thu 15 Oct");
        assert_eq!(clock.list_time(now - 7 * DAY), "Sat 10 Oct");
        assert_eq!(clock.next_day_ms(), now + 9 * 3_600_000 + 30 * 60_000);
    }

    // Look acceptance 6: before yesterday a row draws the short weekday,
    // day and month, the last week's days included, and the year only
    // when it is not the current one -- by the calendar, so four days
    // back across New Year is another year while a day in January is
    // this one. Mutations: the year decided by days ago, not the date's
    // year; `DateRowThisYear` in every year; a weekday off by one.
    #[test]
    fn a_row_date_names_its_year_only_outside_this_one() {
        const DAY: u64 = 86_400_000;
        // 2026-10-24 12:00 UTC, a Saturday.
        const NOW: u64 = 1_792_843_200_000;
        let clock = Clock::new(|| NOW, |_| 0);
        assert_eq!(clock.list_time(NOW - 7 * DAY), "Sat 17 Oct");
        assert_eq!(clock.list_time(NOW - 6 * DAY), "Sun 18 Oct");
        assert_eq!(clock.list_time(NOW - 372 * DAY), "Fri 17 Oct 2025");
        // 2027-01-02 12:00 UTC, a Saturday.
        let new_year = NOW + 70 * DAY;
        let january = Clock::new(move || new_year, |_| 0);
        assert_eq!(january.list_time(new_year - DAY), "Yesterday", "control");
        assert_eq!(january.list_time(new_year - 4 * DAY), "Tue 29 Dec 2026");
        assert_eq!(january.row_date(new_year), "Sat 2 Jan");
        // The local date, not UTC's: 23:30 UTC on the 17th is the 18th at
        // UTC+1.
        let east = Clock::new(|| NOW, |_| 3600);
        assert_eq!(
            east.list_time(NOW - 7 * DAY + 11 * 3_600_000 + 1_800_000),
            "Sun 18 Oct"
        );
    }

    // Look acceptance 8: a day separator is Today, Yesterday, else the
    // whole date, never the weekday alone it was within the last week.
    // Mutation: `separator` through `row_date` for the Weekday arm.
    #[test]
    fn a_separator_before_yesterday_is_the_whole_date() {
        const DAY: u64 = 86_400_000;
        // 2026-10-24 12:00 UTC, a Saturday.
        const NOW: u64 = 1_792_843_200_000;
        let clock = Clock::new(|| NOW, |_| 0);
        assert_eq!(clock.separator(NOW), "Today");
        assert_eq!(clock.separator(NOW - DAY), "Yesterday");
        assert_eq!(clock.separator(NOW - 2 * DAY), "Thursday, 22 October 2026");
        assert_eq!(clock.separator(NOW - 7 * DAY), "Saturday, 17 October 2026");
        assert_eq!(clock.separator(NOW - 372 * DAY), "Friday, 17 October 2025");
    }

    #[test]
    fn where_midnight_does_not_exist_the_next_day_begins_at_the_change() {
        const HOUR: u64 = 3_600_000;
        const DAY: u64 = 24 * HOUR;
        // A zone at UTC-4 whose clocks go from 00:00 to 01:00 (UTC-3) as
        // the day changes, so local midnight never happens: the change is
        // at 04:00 UTC on 2026-10-18. Now is 22:00 local, 02:00 UTC.
        let change = 20_744 * DAY + 4 * HOUR;
        let now = change - 2 * HOUR;
        let clock = Clock::new(
            move || now,
            move |ms| if ms < change { -4 * 3_600 } else { -3 * 3_600 },
        );
        assert_eq!(
            clock.next_day_ms(),
            change,
            "the first instant of the new day"
        );
        // An hour before the change, still the same: never a second away.
        let later = change - HOUR / 2;
        let clock = Clock::new(
            move || later,
            move |ms| if ms < change { -4 * 3_600 } else { -3 * 3_600 },
        );
        assert_eq!(clock.next_day_ms(), change);
    }

    #[test]
    fn the_next_day_is_midnight_in_the_offset_then_in_force() {
        const HOUR: u64 = 3_600_000;
        const DAY: u64 = 24 * HOUR;
        // 2026-10-17 14:30 UTC; the zone is UTC+1 until 18:00 UTC, then
        // UTC+2, as on a spring-forward day.
        let now = 20_743 * DAY + 14 * HOUR + 30 * 60_000;
        let change = 20_743 * DAY + 18 * HOUR;
        let clock = Clock::new(
            move || now,
            move |ms| if ms < change { 3_600 } else { 7_200 },
        );
        // Local midnight is 2026-10-18 00:00 at UTC+2: 22:00 UTC. Now's
        // offset would have put it at 23:00, an hour late.
        assert_eq!(clock.next_day_ms(), 20_743 * DAY + 22 * HOUR);
    }
}
