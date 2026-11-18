//! Folder order matches Studio's English localeCompare, including accented names.
use std::cmp::Ordering;

pub fn project_names(a: &str, b: &str) -> Ordering {
    english(&a.to_lowercase(), &b.to_lowercase()).then_with(|| english(a, b))
}

#[cfg(not(target_os = "macos"))]
fn english(a: &str, b: &str) -> Ordering {
    a.cmp(b)
}

#[cfg(target_os = "macos")]
fn english(a: &str, b: &str) -> Ordering {
    use std::ffi::c_void;
    type Ref = *const c_void;
    #[repr(C)]
    struct Range {
        location: isize,
        length: isize,
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithBytes(allocator: Ref, bytes: *const u8, length: isize, encoding: u32, external: u8)
            -> Ref;
        fn CFStringGetLength(text: Ref) -> isize;
        fn CFLocaleCreate(allocator: Ref, identifier: Ref) -> Ref;
        fn CFStringCompareWithOptionsAndLocale(a: Ref, b: Ref, range: Range, options: usize, locale: Ref) -> isize;
        fn CFRelease(object: Ref);
    }
    struct Object(Ref);
    impl Object {
        fn string(text: &str) -> Option<Self> {
            // SAFETY: the byte slice remains valid for the call; CF copies UTF-8.
            let object =
                unsafe { CFStringCreateWithBytes(std::ptr::null(), text.as_ptr(), text.len() as isize, 0x08000100, 0) };
            (!object.is_null()).then_some(Self(object))
        }
    }
    impl Drop for Object {
        fn drop(&mut self) {
            // SAFETY: each non-null Create result is owned and released exactly once.
            unsafe { CFRelease(self.0) };
        }
    }
    let (Some(left), Some(right), Some(identifier)) = (Object::string(a), Object::string(b), Object::string("en_US"))
    else {
        return a.cmp(b);
    };
    // SAFETY: the identifier is a live CFString; null selects the default allocator.
    let locale = unsafe { CFLocaleCreate(std::ptr::null(), identifier.0) };
    if locale.is_null() {
        return a.cmp(b);
    }
    let locale = Object(locale);
    // Localized + canonical (nonliteral) comparison preserves Intl's Unicode equivalence.
    // https://developer.apple.com/documentation/corefoundation/cfstringcomparewithoptionsandlocale(_:_:_:_:_:)
    // SAFETY: all objects stay alive, and the range covers exactly the left CFString.
    let result = unsafe {
        CFStringCompareWithOptionsAndLocale(
            left.0,
            right.0,
            Range { location: 0, length: CFStringGetLength(left.0) },
            48,
            locale.0,
        )
    };
    result.cmp(&0)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    #[test]
    fn folder_order_matches_the_studio_intl_english_reference() {
        let mut names = vec![
            "Zeta.JSON",
            "alfa.json",
            "Élan.json",
            "eclair.json",
            "ábaco.json",
            "Alpha.json",
            "alpha.json",
            "ß.json",
            "ss.json",
        ];
        names.sort_by(|a, b| project_names(a, b));
        assert_eq!(
            names,
            [
                "ábaco.json",
                "alfa.json",
                "alpha.json",
                "Alpha.json",
                "eclair.json",
                "Élan.json",
                "ss.json",
                "ß.json",
                "Zeta.JSON"
            ]
        );
        assert_eq!(project_names("é.json", "e\u{301}.json"), Ordering::Equal);
    }
}
