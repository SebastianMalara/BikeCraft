//! Studio's ungrouped numeric readouts (number, rather than fixed decimal).
pub fn number(value: f64, digits: usize, language: &str) -> String {
    if !value.is_finite() {
        return "—".into();
    }
    let text = format!("{value:.digits$}");
    let text = if digits > 0 { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text };
    if language == "en" {
        text
    } else {
        text.replace('.', ",")
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn studio_readouts_round_without_grouping_or_trailing_zeros_in_all_six_languages() {
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            assert_eq!(super::number(1234., 1, language), "1234");
            assert_eq!(super::number(12.346, 2, language), if language == "en" { "12.35" } else { "12,35" });
        }
    }
}

/// Keep Studio's inch primes and symbols readable using the font already shipped for sheets.
pub fn install_symbol_fallback(context: &eframe::egui::Context) {
    use eframe::egui::{FontData, FontDefinitions};
    let mut fonts = FontDefinitions::default();
    let name = "studio-symbols".to_string();
    fonts.font_data.insert(
        name.clone(),
        std::sync::Arc::new(FontData::from_static(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/bikecraft-sheet-pdf/assets/DejaVuSans.ttf"
        )))),
    );
    for family in fonts.families.values_mut() {
        family.push(name.clone());
    }
    context.set_fonts(fonts);
}
#[cfg(test)]
mod font_tests {
    #[test]
    fn studio_wheel_inch_primes_have_real_glyphs() {
        use eframe::egui;
        let context = egui::Context::default();
        super::install_symbol_fallback(&context);
        let _ = context.run_ui(Default::default(), |ui| {
            ui.fonts_mut(|fonts| {
                for glyph in ['″', '×', '°', '→'] {
                    assert!(fonts.has_glyph(&egui::FontId::default(), glyph), "Missing {glyph}");
                }
            })
        });
    }
}

/// Match Studio's medium date / short time in the system zone, using the native locale.
pub fn date(seconds: i64, language: &str) -> String {
    #[cfg(target_os = "macos")]
    if let Some(text) = native_date(seconds, language) {
        return text;
    }
    let _ = language;
    seconds.to_string()
}
#[cfg(target_os = "macos")]
fn native_date(seconds: i64, language: &str) -> Option<String> {
    use std::{
        ffi::{c_char, c_void, CStr, CString},
        ptr,
    };
    type Ref = *const c_void;
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(a: Ref, s: *const c_char, encoding: u32) -> Ref;
        fn CFLocaleCreate(a: Ref, locale: Ref) -> Ref;
        fn CFDateFormatterCreate(a: Ref, locale: Ref, date_style: isize, time_style: isize) -> Ref;
        fn CFDateFormatterCreateStringWithAbsoluteTime(a: Ref, formatter: Ref, time: f64) -> Ref;
        fn CFStringGetLength(s: Ref) -> isize;
        fn CFStringGetCString(s: Ref, buffer: *mut c_char, size: isize, encoding: u32) -> u8;
        fn CFRelease(value: Ref);
    }
    struct Owned(Ref);
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe {
                if !self.0.is_null() {
                    CFRelease(self.0)
                }
            }
        }
    }
    unsafe {
        let code = CString::new(language).ok()?;
        let name = Owned(CFStringCreateWithCString(ptr::null(), code.as_ptr(), 0x08000100));
        if name.0.is_null() {
            return None;
        }
        let locale = Owned(CFLocaleCreate(ptr::null(), name.0));
        if locale.0.is_null() {
            return None;
        }
        let formatter = Owned(CFDateFormatterCreate(ptr::null(), locale.0, 2, 1));
        if formatter.0.is_null() {
            return None;
        }
        let text =
            Owned(CFDateFormatterCreateStringWithAbsoluteTime(ptr::null(), formatter.0, seconds as f64 - 978307200.));
        if text.0.is_null() {
            return None;
        }
        let capacity = (CFStringGetLength(text.0) as usize).checked_mul(4)?.checked_add(1)?;
        let mut buffer = vec![0; capacity];
        if CFStringGetCString(text.0, buffer.as_mut_ptr() as *mut c_char, capacity as isize, 0x08000100) == 0 {
            return None;
        }
        Some(CStr::from_ptr(buffer.as_ptr() as *const c_char).to_string_lossy().into_owned())
    }
}

pub fn archive_date(iso: &str, language: &str) -> String {
    fn seconds(iso: &str) -> Option<i64> {
        let n = |a, b| iso.get(a..b)?.parse::<i64>().ok();
        if iso.get(4..5) != (Some("-")) || iso.get(7..8) != Some("-") || iso.get(10..11) != Some("T") {
            return None;
        }
        let (mut y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
        let (h, min, s) = (n(11, 13)?, n(14, 16)?, n(17, 19)?);
        if !(1..=12).contains(&m)
            || !(1..=31).contains(&d)
            || !(0..24).contains(&h)
            || !(0..60).contains(&min)
            || !(0..60).contains(&s)
        {
            return None;
        }
        if !(iso.ends_with('Z') || iso.ends_with("+00:00")) {
            return None;
        }
        y -= i64::from(m <= 2);
        let era = y.div_euclid(400);
        let year = y - era * 400;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
        let days = era * 146097 + year * 365 + year / 4 - year / 100 + doy - 719468;
        Some(days * 86400 + h * 3600 + min * 60 + s)
    }
    seconds(iso).map_or_else(|| iso.into(), |v| date(v, language))
}
#[cfg(test)]
mod date_tests {
    #[test]
    fn archive_and_relay_dates_share_the_native_locale_and_system_zone() {
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            assert_eq!(super::archive_date("1970-01-01T00:00:00.000+00:00", language), super::date(0, language));
            assert_eq!(super::archive_date("2023-11-14T22:13:20Z", language), super::date(1700000000, language));
            assert!(!super::date(1700000000, language).is_empty());
        }
        assert_eq!(super::archive_date("unknown", "en"), "unknown");
    }
}
