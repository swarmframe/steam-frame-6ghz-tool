//! Presentation of current-program and retained-service logs; no device access.
use aho_corasick::AhoCorasick;
use std::sync::LazyLock;
use windows_sys::Win32::{
    Foundation::SYSTEMTIME,
    System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx,
        TIME_ZONE_ID_INVALID,
    },
};

static ERROR_MARKERS: LazyLock<AhoCorasick> = LazyLock::new(|| {
    AhoCorasick::new([
        "[ERROR]", "Err(", "uncertain=true", "权限不足", "拒绝访问", "操作结果不确定",
        "执行中断", "意外终止", "自动应用已暂停", "自动应用暂停", "超时；", "本次失败",
        "失败：", "失败 /", "失败:", "错误：", "错误 ", "Error:", "error:", "Permission denied",
        "No such file or directory",
    ]).expect("valid log error markers")
});
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Info,
    Warning,
    Error,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Program,
    Service,
}
impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Program => "程序",
            Self::Service => "服务",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Program,
    Service,
}
impl Filter {
    pub fn matches(self, source: Source) -> bool {
        matches!(
            (self, source),
            (Self::All, _) | (Self::Program, Source::Program) | (Self::Service, Source::Service)
        )
    }
}
#[derive(Clone, Debug)]
pub struct Row {
    pub time: String,
    pub source: Source,
    pub level: Level,
    pub text: String,
}

pub fn level(text: &str) -> Level {
    let text = text.trim_start();
    if text.starts_with("[WARN]") || text.starts_with("[WARNING]") {
        return Level::Warning;
    }
    if text.starts_with("panic role=")
        || text.strip_prefix("[exit ").and_then(|s| s.strip_suffix(']'))
            .and_then(|s| s.parse::<i32>().ok()).is_some_and(|code| code != 0)
        || ERROR_MARKERS.is_match(text)
        || text.split("result=").skip(1).any(|s| {
            s.split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|n| n != 0)
        })
    {
        Level::Error
    } else if text.contains("[WARN]") || text.contains("未验证") || text.contains("尚未验证")
    {
        Level::Warning
    } else {
        Level::Info
    }
}
fn parse(log: &crate::logs::RecentLines, source: Source) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut time = String::new();
    let mut inherited = Level::Info;
    for line in log.iter().flat_map(|record| record.split('\n')) {
        let line = line.strip_suffix('\r').unwrap_or(line);
        // File headings stay in export; they aren't execution events.
        if line.starts_with("--- ") && line.ends_with(" ---") {
            continue;
        }
        let timestamp = line.strip_prefix('[')
            .and_then(|line| {
                let stamp = utc_timestamp_prefix(line)?;
                let body = line[stamp.len()..].strip_prefix("] ")?;
                Some((stamp, body))
            });
        let (body, severity) = if let Some((stamp, body)) = timestamp {
            time = stamp.to_owned();
            inherited = level(body);
            (body, inherited)
        } else {
            let own = level(line);
            (line, if own == Level::Info { inherited } else { own })
        };
        rows.push(Row {
            time: time.clone(),
            source,
            level: severity,
            text: body
                .strip_prefix("[ERROR] ")
                .or_else(|| body.strip_prefix("[WARN] "))
                .or_else(|| body.strip_prefix("[WARNING] "))
                .unwrap_or(body)
                .to_owned(),
        });
    }
    rows
}
pub fn merge(program: &crate::logs::RecentLines, service: &crate::logs::RecentLines) -> Vec<Row> {
    let mut rows = parse(program, Source::Program);
    rows.extend(parse(service, Source::Service));
    rows.sort_by(|a, b| timestamp_sort_key(&a.time).cmp(timestamp_sort_key(&b.time)));
    rows
}

fn timestamp_sort_key(stamp: &str) -> &str {
    // A whole second and the same timestamp with .000 represent the same instant.
    stamp.strip_suffix(".000Z").or_else(|| stamp.strip_suffix('Z')).unwrap_or(stamp)
}

/// The UTC prefixes emitted by the desktop logger and the SteamOS watcher.
pub fn utc_timestamp_prefix(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let end = match bytes.get(19..)? {
        [b'Z', ..] => 20,
        [b'.', a, b, c, b'Z', ..] if [a, b, c].iter().all(|digit| digit.is_ascii_digit()) => 24,
        _ => return None,
    };
    bytes[..19].iter().zip(b"0000-00-00T00:00:00").all(|(&byte, &expected)| {
        if expected == b'0' { byte.is_ascii_digit() } else { byte == expected }
    }).then(|| &text[..end])
}

/// Read the Windows time zone once per preview so all rows use the same settings.
pub struct LocalTimeZone(Option<DYNAMIC_TIME_ZONE_INFORMATION>);

impl LocalTimeZone {
    pub fn current() -> Self {
        let mut info = DYNAMIC_TIME_ZONE_INFORMATION::default();
        let result = unsafe { GetDynamicTimeZoneInformation(&mut info) };
        Self((result != TIME_ZONE_ID_INVALID).then_some(info))
    }

    pub fn format(&self, stamp: &str) -> String {
        let Some(info) = self.0.as_ref() else {
            return stamp.to_owned();
        };
        if utc_timestamp_prefix(stamp) != Some(stamp) {
            return stamp.to_owned();
        }
        let part = |start, end| stamp[start..end].parse().expect("validated timestamp digits");
        let utc = SYSTEMTIME {
            wYear: part(0, 4), wMonth: part(5, 7), wDayOfWeek: 0,
            wDay: part(8, 10), wHour: part(11, 13), wMinute: part(14, 16),
            wSecond: part(17, 19), wMilliseconds: if stamp.len() == 24 { part(20, 23) } else { 0 },
        };
        let mut local = utc;
        if unsafe { SystemTimeToTzSpecificLocalTimeEx(info, &utc, &mut local) } == 0 {
            return stamp.to_owned();
        }
        let mut time = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute, local.wSecond);
        if stamp.len() == 24 {
            use std::fmt::Write as _;
            let _ = write!(time, ".{:03}", local.wMilliseconds);
        }
        time
    }
}

/// Convert a stored UTC timestamp for display only; exported logs remain UTC.
pub fn local_time(stamp: &str) -> String {
    LocalTimeZone::current().format(stamp)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merges_sources_in_time_order_and_keeps_multiline_errors_red() {
        let mut program = crate::logs::RecentLines::default();
        program.push("[2026-09-26T08:00:02.000Z] [ERROR] 权限不足\n请以管理员身份运行");
        let mut service = crate::logs::RecentLines::default();
        service.push("[2026-09-26T08:00:01.000Z] result=0, bytes=336");
        service.push("[2026-09-26T08:00:03.000Z] 执行结果：Err(拒绝)；uncertain=true");
        let rows = merge(&program, &service);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].source, Source::Service);
        assert_eq!(rows[0].level, Level::Info);
        assert_eq!(rows[1].level, Level::Error);
        assert_eq!(rows[2].level, Level::Error);
        assert_eq!(rows[3].level, Level::Error);
        assert!(Filter::All.matches(Source::Service));
        assert!(!Filter::Program.matches(Source::Service));
        assert!(Filter::Service.matches(Source::Service));
    }
    #[test]
    fn merges_second_and_millisecond_timestamps_in_order() {
        let mut program = crate::logs::RecentLines::default();
        program.push("[2026-09-26T08:00:02Z] first");
        program.push("[2026-09-26T08:00:02.125Z] third");
        let mut service = crate::logs::RecentLines::default();
        service.push("[2026-09-26T08:00:02.000Z] second");
        service.push("[2026-09-26T08:00:03Z] fourth");

        let rows = merge(&program, &service);
        let messages: Vec<_> = rows.iter().map(|row| row.text.as_str()).collect();
        assert_eq!(messages, ["first", "second", "third", "fourth"]);
    }
    #[test]
    fn errors_are_distinct_from_warnings_and_success() {
        for text in [
            "result=5, bytes=0",
            "错误：模拟失败",
            "操作结果不确定",
            "自动应用暂停",
        ] {
            assert_eq!(level(text), Level::Error);
        }
        for text in [
            "result=0, bytes=336",
            "执行结果：Ok(US)；uncertain=false",
            "遇到异常时不自动重试",
        ] {
            assert_eq!(level(text), Level::Info);
        }
        assert_eq!(level("驱动版本未验证"), Level::Warning);
        assert_eq!(level("[WARN] 跳过设备：Permission denied"), Level::Warning);
        assert_eq!(level("[WARNING] 连接超时；稍后重试"), Level::Warning);
    }

    #[test]
    fn timestamps_are_localized_only_for_display() {
        let stored = "2026-09-26T08:00:02.000Z";
        assert_eq!(local_time("invalid"), "invalid");
        assert!(!local_time(stored).ends_with('Z'));
        let mut program = crate::logs::RecentLines::default();
        program.push(&format!("[{stored}] event"));
        assert_eq!(merge(&program, &crate::logs::RecentLines::default())[0].time, stored);
    }
}
