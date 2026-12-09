//! Dates, comme les *timestamps* d'Org : dans le fichier,
//! `<2026-12-08 Tue 10:00-12:00 +1w -3d>` (active) ou `[2026-12-08 Tue]`
//! (inactive), plage `<…>--<…>` ; dans la page, `mar. 8 déc. 2026
//! 10:00–12:00, chaque semaine, alerte 3 jours avant` (`Timestamp::display`).
//! Une date se saisit dans la barre d'état (`read_input`) : `demain`, `ven`,
//! `+3`, `15/12`, `8 déc 10h`, `2026-12-08 +1w`…
//!
//! Calcul du calendrier fait ici (grégorien proleptique), sans dépendance ;
//! seule `Date::today` demande le fuseau local au système.

use std::fmt::Write as _;

/// Jour du calendrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

/// Heure d'une journée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    pub hour: u32,
    pub minute: u32,
}

/// Unité d'une répétition, d'une alerte ou d'un écart : `h`, `d`, `w`, `m`,
/// `y` dans le fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    Hour,
    Day,
    Week,
    Month,
    Year,
}

/// Façon de répéter une tâche faite (Org) : `+` décale une fois, `++`
/// jusqu'à une date à venir, `.+` à partir d'aujourd'hui.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepeatKind {
    Cumulate,
    CatchUp,
    Restart,
}

/// `+1w` : répéter tous les `value` `unit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Repeater {
    pub kind: RepeatKind,
    pub value: u32,
    pub unit: Unit,
}

/// `-3d` : prévenir `value` `unit` avant une échéance ; `--3d` : seulement
/// pour la première occurrence d'une date répétée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Warning {
    pub value: u32,
    pub unit: Unit,
    pub first_only: bool,
}

/// Une date d'Org, avec heure, plage, répétition et alerte facultatives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timestamp {
    /// `<…>` : active (rendez-vous, échéance) ; `[…]` : inactive (simple
    /// mention).
    pub active: bool,
    pub date: Date,
    pub time: Option<Time>,
    /// Fin d'une plage horaire le même jour (`10:00-12:00`).
    pub end_time: Option<Time>,
    /// Fin d'une plage de jours (`<…>--<…>`), avec son heure.
    pub end: Option<(Date, Option<Time>)>,
    pub repeater: Option<Repeater>,
    pub warning: Option<Warning>,
}

const DAYS_EN: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const DAYS_FR: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];
const MONTHS_FR: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];
const DAY_NAMES_FR: [&str; 7] = [
    "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
];
const MONTH_NAMES_FR: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// Avertissement par défaut avant une échéance, en jours
/// (`org-deadline-warning-days`).
pub(crate) const DEADLINE_WARNING_DAYS: i64 = 14;

impl Date {
    /// Date valide, ou `None`.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        ((1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month))
            .then_some(Self { year, month, day })
    }

    /// Jours depuis le 1er janvier 1970.
    pub fn days(self) -> i64 {
        let (m, d) = (i64::from(self.month), i64::from(self.day));
        let y = i64::from(self.year) - i64::from(m <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Self { year, month, day }
    }

    /// Jour de la semaine, 0 pour lundi.
    pub fn weekday(self) -> usize {
        (self.days() + 3).rem_euclid(7) as usize
    }

    pub fn add_days(self, n: i64) -> Self {
        Self::from_days(self.days() + n)
    }

    /// `n` mois plus tard (ou plus tôt) ; le jour est ramené à la fin d'un
    /// mois plus court (31 janvier + 1 mois : 28 ou 29 février).
    pub fn add_months(self, n: i64) -> Self {
        let index = i64::from(self.year) * 12 + i64::from(self.month) - 1 + n;
        let year = index.div_euclid(12) as i32;
        let month = index.rem_euclid(12) as u32 + 1;
        Self {
            year,
            month,
            day: self.day.min(days_in_month(year, month)),
        }
    }

    /// Décalage de `n` jours, semaines, mois ou années (les heures ne
    /// changent pas le jour).
    pub fn add(self, n: i64, unit: Unit) -> Self {
        match unit {
            Unit::Hour => self,
            Unit::Day => self.add_days(n),
            Unit::Week => self.add_days(7 * n),
            Unit::Month => self.add_months(n),
            Unit::Year => self.add_months(12 * n),
        }
    }

    /// Aujourd'hui, dans le fuseau de l'utilisateur.
    pub fn today() -> Self {
        now().0
    }

    /// `mar. 8 déc. 2026`.
    pub fn display(self) -> String {
        format!(
            "{} {} {} {}",
            DAYS_FR[self.weekday()],
            self.day,
            MONTHS_FR[self.month as usize - 1],
            self.year
        )
    }

    /// `mardi 8 décembre 2026` (en-têtes de l'agenda).
    pub fn long_display(self) -> String {
        format!(
            "{} {} {} {}",
            DAY_NAMES_FR[self.weekday()],
            self.day,
            MONTH_NAMES_FR[self.month as usize - 1],
            self.year
        )
    }

    /// Lundi de la semaine de ce jour.
    pub fn monday(self) -> Self {
        self.add_days(-(self.weekday() as i64))
    }

    /// Numéro de la semaine ISO 8601 (la semaine 1 contient le premier
    /// jeudi de l'année).
    pub fn iso_week(self) -> u32 {
        let thursday = self.add_days(3 - self.weekday() as i64);
        let first = Date {
            year: thursday.year,
            month: 1,
            day: 1,
        };
        ((thursday.days() - first.days()) / 7 + 1) as u32
    }

    /// `2026-12-08 Tue`, comme dans le fichier.
    fn write(self, out: &mut String) {
        self.write_iso(out);
        let _ = write!(out, " {}", DAYS_EN[self.weekday()]);
    }

    /// `2026-12-08`.
    fn write_iso(self, out: &mut String) {
        let _ = write!(out, "{:04}-{:02}-{:02}", self.year, self.month, self.day);
    }
}

/// Jour et heure (à la minute) de maintenant, dans le fuseau de
/// l'utilisateur.
pub fn now() -> (Date, Time) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let local = now + local_offset(now);
    let minutes = local.rem_euclid(86_400) / 60;
    (
        Date::from_days(local.div_euclid(86_400)),
        Time {
            hour: (minutes / 60) as u32,
            minute: (minutes % 60) as u32,
        },
    )
}

/// Jour, dans le fuseau de l'utilisateur, de l'instant `seconds` (depuis
/// 1970, comme la date de modification d'un fichier).
pub fn local_date(seconds: i64) -> Date {
    Date::from_days((seconds + local_offset(seconds)).div_euclid(86_400))
}

/// Décalage du fuseau local, en secondes, à l'instant `now`.
fn local_offset(now: i64) -> i64 {
    let time = now as libc::time_t;
    // SAFETY : `localtime_r` remplit la structure fournie, sans état partagé.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            0
        } else {
            tm.tm_gmtoff as i64
        }
    }
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Time {
    pub fn new(hour: u32, minute: u32) -> Option<Self> {
        (hour < 24 && minute < 60).then_some(Self { hour, minute })
    }

    /// Minutes depuis minuit.
    pub fn minutes(self) -> u32 {
        self.hour * 60 + self.minute
    }
}

impl std::fmt::Display for Time {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

impl Unit {
    fn letter(self) -> char {
        match self {
            Unit::Hour => 'h',
            Unit::Day => 'd',
            Unit::Week => 'w',
            Unit::Month => 'm',
            Unit::Year => 'y',
        }
    }

    /// Lettre du fichier (`hdwmy`), ou aussi, à la saisie, en français
    /// (`j` jour, `s` semaine, `a` année).
    fn from_letter(c: char, french: bool) -> Option<Self> {
        Some(match c {
            'h' => Unit::Hour,
            'd' => Unit::Day,
            'w' => Unit::Week,
            'm' => Unit::Month,
            'y' => Unit::Year,
            'j' if french => Unit::Day,
            's' if french => Unit::Week,
            'a' if french => Unit::Year,
            _ => return None,
        })
    }

    /// `3 jours`, `1 semaine`.
    fn words(self, n: u32) -> String {
        let (one, many) = match self {
            Unit::Hour => ("heure", "heures"),
            Unit::Day => ("jour", "jours"),
            Unit::Week => ("semaine", "semaines"),
            Unit::Month => ("mois", "mois"),
            Unit::Year => ("an", "ans"),
        };
        format!("{n} {}", if n > 1 { many } else { one })
    }

    fn feminine(self) -> bool {
        matches!(self, Unit::Hour | Unit::Week)
    }

    /// Durée approchée en jours (alerte avant une échéance).
    fn days(self, n: u32) -> i64 {
        let n = i64::from(n);
        match self {
            Unit::Hour => n / 24,
            Unit::Day => n,
            Unit::Week => 7 * n,
            Unit::Month => 30 * n,
            Unit::Year => 365 * n,
        }
    }
}

/// `3d` → (3, jour).
fn amount(text: &str, french: bool) -> Option<(u32, Unit)> {
    let unit = text.chars().last()?;
    let digits = &text[..text.len() - unit.len_utf8()];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((digits.parse().ok()?, Unit::from_letter(unit, french)?))
}

impl Repeater {
    fn prefix(self) -> &'static str {
        match self.kind {
            RepeatKind::Cumulate => "+",
            RepeatKind::CatchUp => "++",
            RepeatKind::Restart => ".+",
        }
    }

    /// `+1w`, `++2d`, `.+1m`.
    fn parse(text: &str, french: bool) -> Option<Self> {
        let (kind, rest) = if let Some(rest) = text.strip_prefix("++") {
            (RepeatKind::CatchUp, rest)
        } else if let Some(rest) = text.strip_prefix(".+") {
            (RepeatKind::Restart, rest)
        } else {
            (RepeatKind::Cumulate, text.strip_prefix('+')?)
        };
        let (value, unit) = amount(rest, french)?;
        (value > 0).then_some(Self { kind, value, unit })
    }

    /// `chaque semaine`, `tous les 3 jours, à venir`.
    fn display(self) -> String {
        let every = if self.value == 1 {
            let unit = self.unit.words(1);
            format!("chaque {}", &unit[2..])
        } else if self.unit.feminine() {
            format!("toutes les {}", self.unit.words(self.value))
        } else {
            format!("tous les {}", self.unit.words(self.value))
        };
        match self.kind {
            RepeatKind::Cumulate => every,
            RepeatKind::CatchUp => format!("{every}, à venir"),
            RepeatKind::Restart => format!("{every}, après fait"),
        }
    }
}

impl Warning {
    /// `-3d`, `--3d`.
    fn parse(text: &str, french: bool) -> Option<Self> {
        let (first_only, rest) = match text.strip_prefix("--") {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('-')?),
        };
        let (value, unit) = amount(rest, french)?;
        Some(Self {
            value,
            unit,
            first_only,
        })
    }

    fn display(self) -> String {
        let first = if self.first_only {
            " (la première fois)"
        } else {
            ""
        };
        format!("alerte {} avant{first}", self.unit.words(self.value))
    }

    /// Jours d'avance de l'alerte.
    pub fn days(self) -> i64 {
        self.unit.days(self.value)
    }
}

/// `10:00` ou `10:00-12:00`.
fn time_range(text: &str) -> Option<(Time, Option<Time>)> {
    let (start, end) = match text.split_once('-') {
        Some((a, b)) => (a, Some(b)),
        None => (text, None),
    };
    let start = clock(start)?;
    let end = match end {
        Some(end) => Some(clock(end)?),
        None => None,
    };
    Some((start, end))
}

/// `9:05`, `10:00` (fichier et saisie) ; `10h`, `10h30` (saisie).
fn clock(text: &str) -> Option<Time> {
    let (h, m) = text
        .split_once(':')
        .or_else(|| text.split_once('h'))
        .unwrap_or((text, ""));
    let digits = |s: &str, max: usize| {
        (!s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u32>().ok())
            .flatten()
    };
    let hour = digits(h, 2)?;
    let minute = if m.is_empty() {
        // `10` seul n'est pas une heure ; `10h` en est une.
        if !text.contains('h') {
            return None;
        }
        0
    } else if m.len() == 2 {
        digits(m, 2)?
    } else {
        return None;
    };
    Time::new(hour, minute)
}

impl Timestamp {
    /// Date du jour `date`, active, sans rien d'autre.
    pub(crate) fn on(date: Date) -> Self {
        Self {
            active: true,
            date,
            time: None,
            end_time: None,
            end: None,
            repeater: None,
            warning: None,
        }
    }

    /// Date du fichier en tête de `text` : `<2026-12-08 Tue 10:00 +1w>`,
    /// `[2026-12-08 Tue]`, plage `<…>--<…>`. Renvoie aussi sa longueur en
    /// octets.
    pub fn parse(text: &str) -> Option<(Self, usize)> {
        let (mut stamp, mut len) = Self::parse_one(text)?;
        let rest = &text[len..];
        if let Some(after) = rest.strip_prefix("--")
            && let Some((end, more)) = Self::parse_one(after)
            && end.active == stamp.active
            && end.end_time.is_none()
            && end.repeater.is_none()
            && end.warning.is_none()
            && stamp.end_time.is_none()
            && (end.date, end.time) >= (stamp.date, stamp.time)
        {
            stamp.end = Some((end.date, end.time));
            len += 2 + more;
        }
        Some((stamp, len))
    }

    fn parse_one(text: &str) -> Option<(Self, usize)> {
        let (active, close) = match text.chars().next()? {
            '<' => (true, '>'),
            '[' => (false, ']'),
            _ => return None,
        };
        let end = text.find(close)?;
        let inner = &text[1..end];
        if inner.contains(['<', '>', '[', ']', '\n']) {
            return None;
        }
        let mut words = inner.split(' ');
        let date = iso_date(words.next()?)?;
        let mut stamp = Self::on(date);
        stamp.active = active;
        for word in words {
            if word.is_empty() {
                return None;
            }
            if stamp.time.is_none()
                && stamp.repeater.is_none()
                && stamp.warning.is_none()
                && let Some((time, end)) = time_range(word)
            {
                stamp.time = Some(time);
                stamp.end_time = end;
            } else if let Some(repeater) = Repeater::parse(word, false)
                && stamp.repeater.is_none()
            {
                stamp.repeater = Some(repeater);
            } else if let Some(warning) = Warning::parse(word, false)
                && stamp.warning.is_none()
            {
                stamp.warning = Some(warning);
            } else if stamp.time.is_none()
                && stamp.repeater.is_none()
                && stamp.warning.is_none()
                && word.chars().all(|c| c.is_alphabetic() || c == '.')
            {
                // Nom du jour, quelle qu'en soit la langue : recalculé.
            } else {
                return None;
            }
        }
        Some((stamp, end + 1))
    }

    /// Texte du fichier.
    pub fn write(&self) -> String {
        let (open, close) = if self.active { ('<', '>') } else { ('[', ']') };
        let mut out = String::new();
        out.push(open);
        self.date.write(&mut out);
        self.write_suffix(&mut out);
        out.push(close);
        if let Some((date, time)) = self.end {
            let _ = write!(out, "--{open}");
            date.write(&mut out);
            if let Some(time) = time {
                let _ = write!(out, " {time}");
            }
            out.push(close);
        }
        out
    }

    /// Ce qui suit le jour, dans le fichier comme à la saisie : heure (et
    /// fin), répétition, alerte (` 10:00-12:00 +1w -3d`).
    fn write_suffix(&self, out: &mut String) {
        if let Some(time) = self.time {
            let _ = write!(out, " {time}");
            if let Some(end) = self.end_time {
                let _ = write!(out, "-{end}");
            }
        }
        if let Some(r) = self.repeater {
            let _ = write!(out, " {}{}{}", r.prefix(), r.value, r.unit.letter());
        }
        if let Some(w) = self.warning {
            let dashes = if w.first_only { "--" } else { "-" };
            let _ = write!(out, " {dashes}{}{}", w.value, w.unit.letter());
        }
    }

    /// Texte affiché dans la page : `mar. 8 déc. 2026 10:00–12:00, chaque
    /// semaine, alerte 3 jours avant`.
    pub fn display(&self) -> String {
        let mut out = self.date.display();
        if let Some(time) = self.time {
            let _ = write!(out, " {time}");
            if let Some(end) = self.end_time {
                let _ = write!(out, "–{end}");
            }
        }
        if let Some((date, time)) = self.end {
            if date != self.date {
                let _ = write!(out, " → {}", date.display());
                if let Some(time) = time {
                    let _ = write!(out, " {time}");
                }
            } else if let Some(time) = time {
                let _ = write!(out, " → {time}");
            }
        }
        if let Some(r) = self.repeater {
            let _ = write!(out, ", {}", r.display());
        }
        if let Some(w) = self.warning {
            let _ = write!(out, ", {}", w.display());
        }
        out
    }

    /// Texte à proposer à la saisie pour modifier cette date ; relu par
    /// `read_input`, il redonne la même date (activité mise à part).
    pub fn input_text(&self) -> String {
        let mut out = String::new();
        self.date.write_iso(&mut out);
        self.write_suffix(&mut out);
        if let Some((date, time)) = self.end {
            out.push_str(" au ");
            date.write_iso(&mut out);
            if let Some(time) = time {
                let _ = write!(out, " {time}");
            }
        }
        out
    }

    /// Décale la date (et la fin d'une plage) de `n` unités.
    pub fn shift(&mut self, n: i64, unit: Unit) {
        if unit == Unit::Hour {
            let Some(time) = self.time else {
                return;
            };
            let minutes = i64::from(time.minutes()) + 60 * n;
            let days = minutes.div_euclid(24 * 60);
            let minutes = minutes.rem_euclid(24 * 60) as u32;
            self.time = Time::new(minutes / 60, minutes % 60);
            self.date = self.date.add_days(days);
            if let Some((date, _)) = &mut self.end {
                *date = date.add_days(days);
            }
            return;
        }
        let before = self.date;
        self.date = self.date.add(n, unit);
        let moved = self.date.days() - before.days();
        if let Some((date, _)) = &mut self.end {
            *date = date.add_days(moved);
        }
    }

    /// Tâche répétée, faite le jour `today` : la date passe à la suivante
    /// selon sa répétition. Faux sans répétition.
    pub fn repeat(&mut self, today: Date) -> bool {
        let Some(r) = self.repeater else {
            return false;
        };
        let n = i64::from(r.value);
        match r.kind {
            RepeatKind::Cumulate => self.shift(n, r.unit),
            RepeatKind::CatchUp => {
                // Au moins une fois, puis jusqu'à une date à venir.
                self.shift(n, r.unit);
                while self.date <= today {
                    self.shift(n, r.unit);
                }
            }
            RepeatKind::Restart => {
                let start = self.date;
                self.date = today;
                if let Some((date, _)) = &mut self.end {
                    *date = date.add_days(today.days() - start.days());
                }
                self.shift(n, r.unit);
            }
        }
        true
    }

    /// Jours de `today` à cette date (négatif : passée).
    pub fn days_from(&self, today: Date) -> i64 {
        self.date.days() - today.days()
    }

    /// Occurrence n° `k` (0 : la date elle-même) d'une date répétée.
    fn nth(&self, k: i64) -> Date {
        let Some(r) = self.repeater else {
            return self.date;
        };
        let step = i64::from(r.value);
        match r.unit {
            // Plusieurs fois par jour : l'agenda la montre chaque jour.
            Unit::Hour => self.date.add_days(k),
            Unit::Day => self.date.add_days(k * step),
            Unit::Week => self.date.add_days(7 * k * step),
            Unit::Month => self.date.add_months(k * step),
            Unit::Year => self.date.add_months(12 * k * step),
        }
    }

    /// Rang de la dernière occurrence qui commence au plus tard le jour
    /// `day`.
    fn last_rank(&self, day: Date) -> Option<i64> {
        if day < self.date {
            return None;
        }
        let Some(r) = self.repeater else {
            return Some(0);
        };
        let step = i64::from(r.value);
        let gap = day.days() - self.date.days();
        let months = (i64::from(day.year) - i64::from(self.date.year)) * 12 + i64::from(day.month)
            - i64::from(self.date.month);
        let mut k = match r.unit {
            Unit::Hour => gap,
            Unit::Day => gap / step,
            Unit::Week => gap / (7 * step),
            Unit::Month => months / step,
            Unit::Year => months / (12 * step),
        };
        // Le mois donne une estimation (fin de mois raccourcie) : on
        // recule au besoin.
        while k > 0 && self.nth(k) > day {
            k -= 1;
        }
        Some(k)
    }

    /// Dernière occurrence qui commence au plus tard le jour `day` : la
    /// date elle-même, ou l'une de ses répétitions (`+1w`…, de quelque
    /// sorte qu'elles soient : l'agenda les projette toutes).
    pub(crate) fn last_start(&self, day: Date) -> Option<Date> {
        self.last_rank(day).map(|k| self.nth(k))
    }

    /// Première occurrence qui commence le jour `day` ou après.
    pub(crate) fn next_start(&self, day: Date) -> Option<Date> {
        let Some(k) = self.last_rank(day) else {
            return Some(self.date);
        };
        match self.nth(k) {
            start if start == day => Some(start),
            _ if self.repeater.is_some() => Some(self.nth(k + 1)),
            _ => None,
        }
    }

    /// Le jour `day` tombe-t-il sur cette date (ou une répétition) ?
    /// `Some((n, total))` : jour `n` (à partir de 1) d'une plage de `total`
    /// jours (`1, 1` pour une date d'un seul jour).
    pub fn occurs_on(&self, day: Date) -> Option<(u32, u32)> {
        let start = self.last_start(day)?;
        let length = self
            .end
            .map_or(0, |(end, _)| end.days() - self.date.days())
            .max(0);
        let n = day.days() - start.days();
        (n <= length).then_some((n as u32 + 1, length as u32 + 1))
    }

    /// Jours d'avance avec lesquels s'annonce l'échéance qui tombe le jour
    /// `occurrence` : son alerte (`-3d`), sauf `--3d` pour une répétition
    /// (pas la date elle-même), et 14 jours sans alerte.
    pub(crate) fn warning_days(&self, occurrence: Date) -> i64 {
        match self.warning {
            Some(w) if !w.first_only || occurrence == self.date => w.days(),
            _ => DEADLINE_WARNING_DAYS,
        }
    }

    /// Échéance dépassée le jour `today` : passée, sur une tâche À FAIRE
    /// (`todo`) ou sur un titre sans état qui ne se répète pas. Celle d'un
    /// titre sans état qui se répète passe à sa prochaine occurrence.
    pub(crate) fn overdue(&self, today: Date, todo: bool) -> bool {
        self.date < today && (todo || self.repeater.is_none())
    }

    /// Jours qui restent avant l'échéance, vue le jour `today`, si elle se
    /// signale : dépassée (négatif, `overdue`) ou assez proche pour son
    /// alerte (`warning_days`). Page et agenda en dépendent.
    pub fn due_in(&self, today: Date, todo: bool) -> Option<i64> {
        if self.overdue(today, todo) {
            return Some(self.date.days() - today.days());
        }
        self.next_start(today).and_then(|next| {
            let days = next.days() - today.days();
            (days <= self.warning_days(next)).then_some(days)
        })
    }
}

/// `2026-12-08`.
fn iso_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    if !(y.bytes().chain(m.bytes()).chain(d.bytes())).all(|b| b.is_ascii_digit()) {
        return None;
    }
    Date::new(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
}

/// Écart relatif à aujourd'hui, en mots : `aujourd'hui`, `demain`, `dans
/// 4 j`, `il y a 3 j`.
pub fn relative(days: i64) -> String {
    match days {
        0 => "aujourd'hui".to_owned(),
        1 => "demain".to_owned(),
        -1 => "hier".to_owned(),
        n if n > 0 => format!("dans {n} j"),
        n => format!("il y a {} j", -n),
    }
}

/// Mot d'une saisie sans accent ni point final, en minuscules.
fn plain(word: &str) -> String {
    word.trim_end_matches('.')
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'û' | 'ù' => 'u',
            'â' | 'à' => 'a',
            'ô' => 'o',
            'î' | 'ï' => 'i',
            '’' => '\'',
            c => c,
        })
        .collect()
}

/// Jour de la semaine (0 : lundi) : `lun`, `lundi`, `mon`, `monday`…
fn weekday_name(word: &str) -> Option<i64> {
    const NAMES: [[&str; 4]; 7] = [
        ["lun", "lundi", "mon", "monday"],
        ["mar", "mardi", "tue", "tuesday"],
        ["mer", "mercredi", "wed", "wednesday"],
        ["jeu", "jeudi", "thu", "thursday"],
        ["ven", "vendredi", "fri", "friday"],
        ["sam", "samedi", "sat", "saturday"],
        ["dim", "dimanche", "sun", "sunday"],
    ];
    NAMES
        .iter()
        .position(|names| names.contains(&word))
        .map(|i| i as i64)
}

/// Mois (1 à 12) : `déc`, `décembre`, `dec`, `december`… (au moins trois
/// lettres, sans accent).
fn month_name(word: &str) -> Option<u32> {
    const NAMES: [&[&str]; 12] = [
        &["janvier", "january"],
        &["fevrier", "february"],
        &["mars", "march"],
        &["avril", "april"],
        &["mai", "may"],
        &["juin", "june"],
        &["juillet", "july"],
        &["aout", "august"],
        &["septembre", "september"],
        &["octobre", "october"],
        &["novembre", "november"],
        &["decembre", "december"],
    ];
    if word.chars().count() < 3 {
        return None;
    }
    // « juil » avant « juin » : les quatre premières lettres départagent.
    NAMES
        .iter()
        .position(|names| names.iter().any(|n| n.starts_with(word)))
        .filter(|&i| !(i == 5 && word == "jui"))
        .map(|i| i as u32 + 1)
}

/// Prochaine date (aujourd'hui compris) du jour `day` du mois.
fn next_day_of_month(day: u32, today: Date) -> Option<Date> {
    (0..12)
        .map(|n| Date {
            day: 1,
            ..today.add_months(n)
        })
        .filter_map(|first| Date::new(first.year, first.month, day))
        .find(|&d| d >= today)
}

/// Prochain jour `day`/`month` (aujourd'hui compris), cette année ou la
/// suivante.
fn next_day_month(day: u32, month: u32, today: Date) -> Option<Date> {
    (0..8)
        .filter_map(|n| Date::new(today.year + n, month, day))
        .find(|&d| d >= today)
}

/// `8/12`, `8/12/2026`, `8.12.26`.
fn numeric_date(word: &str, today: Date) -> Option<Date> {
    let parts: Vec<&str> = word.split(['/', '.']).collect();
    let number = |s: &str| {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<i32>().ok())
            .flatten()
    };
    match parts.as_slice() {
        [d, m] => next_day_month(number(d)? as u32, number(m)? as u32, today),
        [d, m, y] => {
            let year = match number(y)? {
                y if y < 100 => 2000 + y,
                y => y,
            };
            Date::new(year, number(m)? as u32, number(d)? as u32)
        }
        _ => None,
    }
}

/// Saisie d'une date dans la barre d'état, à la manière d'Org mais en
/// français, mots séparés par des espaces :
///
/// - le jour : `aujourd'hui` (ou `.`, ou rien), `demain`, `hier`, un jour
///   de la semaine (`ven`, le prochain, aujourd'hui compris), `15` (le
///   prochain 15 du mois), `8/12`, `8/12/2026`, `8 déc`, `8 déc 2027`,
///   `2026-12-08`, ou un écart : `+3` (jours), `+2s` (semaines, aussi
///   `w`), `-1m` (mois), `+1a` (années, aussi `y`) ;
/// - l'heure : `10:00`, `10h`, `10h30`, plage `10:00-12:00` ;
/// - après le jour, une répétition `+1s`, `++1j`, `.+1m` et une alerte
///   `-3j`, `--3j` ;
/// - une plage de jours : `8/12 au 10/12` (ou `--`, `→`) ; un écart après
///   `au` part du premier jour.
///
/// `Err` : le premier mot non compris (ou la plage à l'envers).
pub fn read_input(input: &str, today: Date) -> Result<Timestamp, String> {
    let words: Vec<&str> = input.split_whitespace().collect();
    let split = words
        .iter()
        .position(|w| matches!(plain(w).as_str(), "au" | "--" | "→" | "->"));
    let (first, second) = match split {
        Some(i) => (&words[..i], Some(&words[i + 1..])),
        None => (&words[..], None),
    };
    let mut stamp = read_part(first, today, true)?;
    if let Some(second) = second {
        let end = read_part(second, stamp.date, false)?;
        if (end.date, end.time) < (stamp.date, stamp.time) {
            return Err(second.join(" "));
        }
        stamp.end = Some((end.date, end.time));
        if end.date == stamp.date && stamp.end_time.is_none() && end.time.is_some() {
            // `10:00 au 12:00` : une plage horaire.
            stamp.end = None;
            stamp.end_time = end.time;
        }
    }
    Ok(stamp)
}

/// Un côté d'une plage : jour, heure, et (`extras`) répétition et alerte.
fn read_part(words: &[&str], today: Date, extras: bool) -> Result<Timestamp, String> {
    let mut date: Option<Date> = None;
    let mut stamp = Timestamp::on(today);
    let mut i = 0;
    while i < words.len() {
        let raw = words[i];
        let word = plain(raw);
        let next = words.get(i + 1).map(|w| plain(w));
        i += 1;
        // `plain` a déjà changé `à` en `a`.
        if matches!(word.as_str(), "le" | "du" | "a") {
            continue;
        }
        if date.is_none() {
            let found = match word.as_str() {
                // `""` : `.` seul (`plain` retire le point final).
                "" | "aujourd'hui" | "auj" | "today" => Some(today),
                "demain" | "tomorrow" => Some(today.add_days(1)),
                "apres-demain" => Some(today.add_days(2)),
                "hier" | "yesterday" => Some(today.add_days(-1)),
                _ => None,
            }
            .or_else(|| {
                let day = weekday_name(&word)?;
                Some(today.add_days((day - today.weekday() as i64).rem_euclid(7)))
            })
            .or_else(|| iso_date(&word))
            .or_else(|| numeric_date(&word, today))
            .or_else(|| relative_input(&word, today));
            if let Some(found) = found {
                date = Some(found);
                continue;
            }
            // `15`, `8 déc`, `8 déc 2027`.
            if let Ok(day) = word.parse::<u32>()
                && word.len() <= 2
            {
                if let Some(month) = next.as_deref().and_then(month_name) {
                    i += 1;
                    let year = words
                        .get(i)
                        .filter(|y| y.len() == 4)
                        .and_then(|y| y.parse::<i32>().ok());
                    let found = match year {
                        Some(year) => {
                            i += 1;
                            Date::new(year, month, day)
                        }
                        None => next_day_month(day, month, today),
                    };
                    date = Some(found.ok_or_else(|| words[i - 2..i].join(" "))?);
                } else {
                    date = Some(next_day_of_month(day, today).ok_or_else(|| raw.to_owned())?);
                }
                continue;
            }
        }
        if stamp.time.is_none()
            && let Some((time, end)) = time_range(&word)
        {
            stamp.time = Some(time);
            stamp.end_time = end;
            continue;
        }
        if extras {
            if stamp.repeater.is_none()
                && let Some(r) = Repeater::parse(&word, true)
            {
                stamp.repeater = Some(r);
                continue;
            }
            if stamp.warning.is_none()
                && let Some(w) = Warning::parse(&word, true)
            {
                stamp.warning = Some(w);
                continue;
            }
        }
        return Err(raw.to_owned());
    }
    stamp.date = date.unwrap_or(today);
    Ok(stamp)
}

/// `+3`, `-2`, `+2s`, `+1m` : écart à partir d'aujourd'hui (en jours sans
/// unité).
fn relative_input(word: &str, today: Date) -> Option<Date> {
    let (sign, rest) = if let Some(rest) = word.strip_prefix('+') {
        (1, rest)
    } else {
        (-1, word.strip_prefix('-')?)
    };
    if rest.starts_with(['+', '-']) {
        return None;
    }
    let (value, unit) = match rest.parse::<u32>() {
        Ok(n) => (n, Unit::Day),
        Err(_) => amount(rest, true)?,
    };
    (unit != Unit::Hour).then(|| today.add(sign * i64::from(value), unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> Date {
        Date::new(y, m, d).unwrap()
    }

    /// Lundi 7 décembre 2026.
    const TODAY: Date = Date {
        year: 2026,
        month: 12,
        day: 7,
    };

    #[test]
    fn the_calendar_counts_days_and_weekdays() {
        assert_eq!(date(1970, 1, 1).days(), 0);
        assert_eq!(date(1970, 1, 1).weekday(), 3, "jeudi");
        assert_eq!(TODAY.weekday(), 0, "lundi");
        for days in [-800_000, -1, 0, 59, 60, 20_000, 1_000_000] {
            assert_eq!(Date::from_days(days).days(), days);
        }
        assert_eq!(date(2024, 2, 28).add_days(1), date(2024, 2, 29));
        assert_eq!(date(2026, 1, 31).add_months(1), date(2026, 2, 28));
        assert_eq!(date(2026, 12, 15).add_months(1), date(2027, 1, 15));
        assert_eq!(date(2026, 3, 15).add_months(-3), date(2025, 12, 15));
        assert!(Date::new(2026, 2, 29).is_none() && Date::new(2026, 13, 1).is_none());
        assert_eq!(TODAY.display(), "lun. 7 déc. 2026");
    }

    #[test]
    fn file_timestamps_are_read_and_written_back() {
        for text in [
            "<2026-12-08 Tue>",
            "[2026-12-08 Tue]",
            "<2026-12-08 Tue 10:00>",
            "<2026-12-08 Tue 10:00-12:30 +1w -3d>",
            "<2026-12-08 Tue ++2d --1w>",
            "<2026-12-08 Tue .+1m>",
            "<2026-12-08 Tue>--<2026-12-10 Thu>",
            "[2026-12-08 Tue 09:00]--[2026-12-08 Tue 17:00]",
        ] {
            let (stamp, len) = Timestamp::parse(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(len, text.len(), "{text}");
            assert_eq!(stamp.write(), text);
        }
        // Nom du jour faux ou en français : recalculé.
        let (stamp, _) = Timestamp::parse("<2026-12-08 lun. 9:05>").unwrap();
        assert_eq!(stamp.write(), "<2026-12-08 Tue 09:05>");
        // Suite : seule la date est lue.
        let (_, len) = Timestamp::parse("<2026-12-08> et").unwrap();
        assert_eq!(len, 12);
        // Plage à l'envers ou d'activités différentes : la première seule.
        let (_, len) = Timestamp::parse("<2026-12-08>--<2026-12-01>").unwrap();
        assert_eq!(len, 12);
        let (_, len) = Timestamp::parse("<2026-12-08>--[2026-12-09]").unwrap();
        assert_eq!(len, 12);
        for text in [
            "<2026-12-32>",
            "<2026-1-08>",
            "<2026-12-08 Tue",
            "<2026-12-08  Tue>",
            "<2026-12-08 Tue 25:00>",
            "<2026-12-08 +1x>",
            "<2026-12-08 +1w Tue>",
            "<texte>",
            "[ ]",
        ] {
            assert!(Timestamp::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn the_page_shows_dates_in_french() {
        let show = |t: &str| Timestamp::parse(t).unwrap().0.display();
        assert_eq!(show("<2026-12-08 Tue>"), "mar. 8 déc. 2026");
        assert_eq!(
            show("<2026-12-08 Tue 10:00-12:00 +1w -3d>"),
            "mar. 8 déc. 2026 10:00–12:00, chaque semaine, alerte 3 jours avant"
        );
        assert_eq!(
            show("<2026-12-08 ++2d>"),
            "mar. 8 déc. 2026, tous les 2 jours, à venir"
        );
        assert_eq!(
            show("<2026-12-08 .+3w>"),
            "mar. 8 déc. 2026, toutes les 3 semaines, après fait"
        );
        assert_eq!(
            show("<2026-12-08>--<2026-12-10>"),
            "mar. 8 déc. 2026 → jeu. 10 déc. 2026"
        );
        assert_eq!(
            show("[2026-12-08 09:00]--[2026-12-08 17:00]"),
            "mar. 8 déc. 2026 09:00 → 17:00"
        );
    }

    #[test]
    fn typed_dates_are_understood() {
        let read = |input: &str| read_input(input, TODAY).map(|s| s.write());
        for (input, expected) in [
            ("", "<2026-12-07 Mon>"),
            (".", "<2026-12-07 Mon>"),
            ("aujourd'hui", "<2026-12-07 Mon>"),
            ("demain", "<2026-12-08 Tue>"),
            ("Hier", "<2026-12-06 Sun>"),
            ("ven", "<2026-12-11 Fri>"),
            ("lundi", "<2026-12-07 Mon>"),
            ("mar.", "<2026-12-08 Tue>"),
            ("fri", "<2026-12-11 Fri>"),
            ("+3", "<2026-12-10 Thu>"),
            ("-1", "<2026-12-06 Sun>"),
            ("+2s", "<2026-12-21 Mon>"),
            ("+1w", "<2026-12-14 Mon>"),
            ("+1m", "<2027-01-07 Thu>"),
            ("+1a", "<2027-12-07 Tue>"),
            ("15", "<2026-12-15 Tue>"),
            ("3", "<2027-01-03 Sun>"),
            ("31/12", "<2026-12-31 Thu>"),
            ("1/12", "<2027-12-01 Wed>"),
            ("8/12/2025", "<2025-12-08 Mon>"),
            ("8.1.27", "<2027-01-08 Fri>"),
            ("2026-12-25", "<2026-12-25 Fri>"),
            ("8 déc", "<2026-12-08 Tue>"),
            ("25 decembre", "<2026-12-25 Fri>"),
            ("1er", "x"),
            ("14 juil. 2027", "<2027-07-14 Wed>"),
            ("10h", "<2026-12-07 Mon 10:00>"),
            ("demain 9h30", "<2026-12-08 Tue 09:30>"),
            ("ven 14:00-15:30", "<2026-12-11 Fri 14:00-15:30>"),
            ("le 15 à 10h", "<2026-12-15 Tue 10:00>"),
            ("lun +1s", "<2026-12-07 Mon +1w>"),
            ("15 ++1m -3j", "<2026-12-15 Tue ++1m -3d>"),
            ("demain .+2j --1s", "<2026-12-08 Tue .+2d --1w>"),
            ("8/12 au 10/12", "<2026-12-08 Tue>--<2026-12-10 Thu>"),
            ("du 8/12 au +2", "<2026-12-08 Tue>--<2026-12-10 Thu>"),
            ("demain 10:00 au 12:00", "<2026-12-08 Tue 10:00-12:00>"),
            (
                "demain 9h au jeu 17h",
                "<2026-12-08 Tue 09:00>--<2026-12-10 Thu 17:00>",
            ),
        ] {
            if expected == "x" {
                assert!(read(input).is_err(), "{input}");
            } else {
                assert_eq!(read(input).as_deref(), Ok(expected), "{input}");
            }
        }
        assert_eq!(read("demain bientôt"), Err("bientôt".into()));
        assert_eq!(read("30/02"), Err("30/02".into()));
        assert!(read("10/12/2026 au 8/12/2026").is_err(), "plage à l'envers");
    }

    #[test]
    fn the_input_text_reads_back_as_the_same_date() {
        for text in [
            "<2026-12-08 Tue>",
            "<2026-12-08 Tue 10:00-12:30 +1w -3d>",
            "<2026-12-08 Tue ++2d --1w>",
            "<2026-12-08 Tue>--<2026-12-10 Thu 18:00>",
        ] {
            let (stamp, _) = Timestamp::parse(text).unwrap();
            assert_eq!(read_input(&stamp.input_text(), TODAY), Ok(stamp), "{text}");
        }
    }

    #[test]
    fn repeated_dates_occur_on_their_days() {
        let stamp = |t: &str| Timestamp::parse(t).unwrap().0;
        let weekly = stamp("<2026-11-02 Mon +1w>");
        assert_eq!(weekly.occurs_on(date(2026, 12, 7)), Some((1, 1)));
        assert_eq!(weekly.occurs_on(date(2026, 12, 8)), None);
        assert_eq!(weekly.occurs_on(date(2026, 10, 26)), None, "avant");
        assert_eq!(
            weekly.next_start(date(2026, 12, 8)),
            Some(date(2026, 12, 14))
        );
        assert_eq!(weekly.next_start(date(2026, 12, 7)), Some(TODAY));
        assert_eq!(weekly.last_start(date(2026, 12, 13)), Some(TODAY));
        // Fin de mois : 31 janvier, puis 28 février, 31 mars.
        let monthly = stamp("<2026-01-31 Sat +1m>");
        assert!(monthly.occurs_on(date(2026, 2, 28)).is_some());
        assert!(monthly.occurs_on(date(2026, 3, 31)).is_some());
        assert!(monthly.occurs_on(date(2026, 3, 28)).is_none());
        let yearly = stamp("<2020-12-09 Wed +1y>");
        assert!(yearly.occurs_on(date(2026, 12, 9)).is_some());
        assert_eq!(yearly.next_start(TODAY), Some(date(2026, 12, 9)));
        // Plage de jours : jour 2 sur 3.
        let range = stamp("<2026-12-08 Tue>--<2026-12-10 Thu>");
        assert_eq!(range.occurs_on(date(2026, 12, 9)), Some((2, 3)));
        assert_eq!(range.occurs_on(date(2026, 12, 11)), None);
        // Sans répétition : rien après la date.
        let once = stamp("<2026-12-01 Tue>");
        assert_eq!(once.next_start(TODAY), None);
        assert_eq!(once.next_start(date(2026, 11, 1)), Some(date(2026, 12, 1)));
        // Alerte : `--` seulement pour la date elle-même.
        let first = stamp("<2026-12-01 Tue +1w --3d>");
        assert_eq!(first.warning_days(date(2026, 12, 1)), 3);
        assert_eq!(first.warning_days(date(2026, 12, 8)), DEADLINE_WARNING_DAYS);
        assert_eq!(
            stamp("<2026-12-01 +1w -3d>").warning_days(date(2026, 12, 8)),
            3
        );
    }

    #[test]
    fn weeks_and_long_names() {
        assert_eq!(TODAY.long_display(), "lundi 7 décembre 2026");
        assert_eq!(TODAY.iso_week(), 50);
        assert_eq!(date(2026, 12, 13).monday(), TODAY);
        assert_eq!(date(2027, 1, 1).iso_week(), 53, "semaine de 2026");
        assert_eq!(date(2026, 1, 1).iso_week(), 1);
    }

    #[test]
    fn done_repeated_tasks_move_to_their_next_date() {
        let next = |text: &str| {
            let mut stamp = Timestamp::parse(text).unwrap().0;
            assert!(stamp.repeat(TODAY));
            stamp.write()
        };
        // `+` : une fois, même dans le passé.
        assert_eq!(next("<2026-11-01 Sun +1w>"), "<2026-11-08 Sun +1w>");
        // `++` : jusqu'à une date à venir.
        assert_eq!(next("<2026-11-01 Sun ++1w>"), "<2026-12-13 Sun ++1w>");
        assert_eq!(next("<2026-12-20 Sun ++1w>"), "<2026-12-27 Sun ++1w>");
        // `.+` : à partir d'aujourd'hui.
        assert_eq!(next("<2026-11-01 Sun .+1m>"), "<2027-01-07 Thu .+1m>");
        assert_eq!(
            next("<2026-12-07 Mon 23:00 +2h>"),
            "<2026-12-08 Tue 01:00 +2h>"
        );
        assert_eq!(
            next("<2026-12-07 Mon +1d>--<2026-12-08 Tue>"),
            "<2026-12-08 Tue +1d>--<2026-12-09 Wed>"
        );
        assert!(!Timestamp::on(TODAY).repeat(TODAY));
        assert_eq!(relative(-3), "il y a 3 j");
        assert_eq!(relative(4), "dans 4 j");
    }
}
