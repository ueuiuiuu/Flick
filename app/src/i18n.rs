//! Small runtime language switch for the application-owned interface text.
//!
//! Simplified Chinese is the source language. Traditional Chinese uses exact
//! translations generated from OpenCC's character and phrase dictionaries,
//! with a dictionary-backed fallback for dynamically formatted messages.
//! English uses the hand-written tables in `i18n_en`.

use std::borrow::Cow;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

use cpui::Locale;

use crate::{i18n_data, i18n_en};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Language {
    #[default]
    Simplified = 0,
    Traditional = 1,
    English = 2,
}

impl Language {
    pub fn key(self) -> &'static str {
        match self {
            Language::Simplified => "zh_cn",
            Language::Traditional => "zh_tw",
            Language::English => "en_us",
        }
    }

    pub fn locale(self) -> Locale {
        match self {
            Language::Simplified => Locale::zh_cn(),
            Language::Traditional => Locale::zh_tw(),
            Language::English => Locale::en(),
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Language::Simplified as u8);

pub fn set_language(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}

pub fn language() -> Language {
    match CURRENT.load(Ordering::Relaxed) {
        value if value == Language::Traditional as u8 => Language::Traditional,
        value if value == Language::English as u8 => Language::English,
        _ => Language::Simplified,
    }
}

fn convert(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 3);
    let mut pos = 0;
    while pos < text.len() {
        let rest = &text[pos..];
        let mut matched = None;
        for &(source, target) in i18n_data::PHRASES {
            if rest.starts_with(source) {
                matched = Some((source.len(), target));
                break;
            }
        }
        if let Some((len, target)) = matched {
            out.push_str(target);
            pos += len;
            continue;
        }
        let ch = rest.chars().next().expect("pos is on a UTF-8 boundary");
        out.push(i18n_data::map_char(ch).unwrap_or(ch));
        pos += ch.len_utf8();
    }
    out
}

/// Translates a static interface string without allocating in Simplified mode.
pub fn tr(source: &'static str) -> Cow<'static, str> {
    match language() {
        Language::Simplified => Cow::Borrowed(source),
        Language::Traditional => match i18n_data::exact(source) {
            Some(exact) => Cow::Borrowed(exact),
            // Newer interface strings not yet in the exact table still go
            // through the OpenCC character/phrase conversion.
            None => Cow::Owned(convert(source)),
        },
        Language::English => Cow::Borrowed(i18n_en::exact(source).unwrap_or(source)),
    }
}

/// Column header for a single user. English uses the singular here while the
/// page title and action label use "Users".
pub fn tr_user_column() -> Cow<'static, str> {
    match language() {
        Language::English => Cow::Borrowed("User"),
        _ => Cow::Borrowed("用户"),
    }
}

/// Converts a formatted or dynamically composed message for display.
pub fn tr_fmt(text: impl Display) -> String {
    let simplified = text.to_string();
    match language() {
        Language::Simplified => simplified,
        Language::Traditional => {
            if let Some(exact) = i18n_data::exact(&simplified) {
                exact.to_string()
            } else {
                convert(&simplified)
            }
        }
        Language::English => i18n_en::convert(&simplified).unwrap_or(simplified),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_switching_handles_common_interface_terms() {
        set_language(Language::Traditional);
        assert_eq!(tr("任务管理器"), "任務管理器");
        assert_eq!(tr("应用历史记录"), "應用歷史記錄");
        assert_eq!(tr("设置"), "設置");
        assert_eq!(
            tr_fmt(format_args!("已结束 {} 个进程", 3)),
            "已結束 3 個進程"
        );

        set_language(Language::English);
        assert_eq!(tr("任务管理器"), "Task Manager");
        assert_eq!(tr("设置"), "Settings");
        assert_eq!(
            tr_fmt(format_args!("已结束 {} 个进程", 3)),
            "Ended 3 processes"
        );
        assert_eq!(
            tr_fmt(format_args!("{} 个进程 · 每 {}刷新", 269, "5 秒")),
            "269 processes · every 5 s"
        );
        assert_eq!(
            tr_fmt(format_args!(
                "用户 {}{} · 每 {}刷新",
                "34062", " · 管理员", "5 秒"
            )),
            "User 34062 · Administrator · every 5 s"
        );
        assert_eq!(tr("不存在的文本"), "不存在的文本");
        assert_eq!(Language::English.key(), "en_us");
        assert_eq!(Language::English.locale().ok, "OK");

        set_language(Language::Simplified);
        assert_eq!(tr("任务管理器"), "任务管理器");
    }
}
