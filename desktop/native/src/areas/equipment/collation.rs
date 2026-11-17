//! Native locale collation for Studio's name-then-descending-revision ordering.
use std::cmp::Ordering;

#[cfg(not(target_os = "macos"))]
pub fn compare(left: &str, right: &str, _language: &str) -> Ordering {
    left.to_lowercase().cmp(&right.to_lowercase()).then_with(|| left.cmp(right))
}

#[cfg(target_os = "macos")]
pub fn compare(left: &str, right: &str, language: &str) -> Ordering {
    use std::ffi::c_void;
    type Ref = *const c_void;
    #[repr(C)]
    struct Range {
        location: isize,
        length: isize,
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithBytes(
            allocator: Ref,
            bytes: *const u8,
            length: isize,
            encoding: u32,
            external: bool,
        ) -> Ref;
        fn CFStringGetLength(string: Ref) -> isize;
        fn CFLocaleCreate(allocator: Ref, identifier: Ref) -> Ref;
        fn CFStringCompareWithOptionsAndLocale(
            left: Ref,
            right: Ref,
            range: Range,
            options: usize,
            locale: Ref,
        ) -> isize;
        fn CFRelease(value: Ref);
    }
    struct Owned(Ref);
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) }
            }
        }
    }
    fn string(value: &str) -> Owned {
        // All inputs are live UTF-8 slices. CoreFoundation copies their bytes;
        // the returned Create-rule reference is released by Owned.
        Owned(unsafe {
            CFStringCreateWithBytes(std::ptr::null(), value.as_ptr(), value.len() as isize, 0x08000100, false)
        })
    }
    let left_cf = string(left);
    let right_cf = string(right);
    let language_cf = string(language);
    if left_cf.0.is_null() || right_cf.0.is_null() || language_cf.0.is_null() {
        return left.cmp(right);
    }
    let locale = Owned(unsafe { CFLocaleCreate(std::ptr::null(), language_cf.0) });
    if locale.0.is_null() {
        return left.cmp(right);
    }
    let result = unsafe {
        CFStringCompareWithOptionsAndLocale(
            left_cf.0,
            right_cf.0,
            Range { location: 0, length: CFStringGetLength(left_cf.0) },
            16, // kCFCompareNonliteral: canonical Unicode equivalents compare equal.
            locale.0,
        )
    };
    result.cmp(&0)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    #[test]
    fn locale_orders_accents_case_and_canonical_equivalents() {
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            let mut names = ["Zulu", "Élite", "Alpha", "alpha", "éclair"];
            names.sort_by(|a, b| compare(a, b, language));
            assert_eq!(names, ["alpha", "Alpha", "éclair", "Élite", "Zulu"], "{language}");
            assert_eq!(compare("é", "e\u{301}", language), Ordering::Equal);
        }
    }
}
