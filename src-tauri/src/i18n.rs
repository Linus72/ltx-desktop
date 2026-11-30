use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

fn catalog() -> &'static HashMap<&'static str, &'static str> {
    static CATALOG: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    CATALOG.get_or_init(|| crate::i18n_en::EN.iter().copied().collect())
}

pub fn text(de: &'static str) -> &'static str {
    if english() {
        catalog().get(de).copied().unwrap_or(de)
    } else {
        de
    }
}

pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    let mut i = 0;
    while let Some(pos) = rest.find("{}") {
        out.push_str(&rest[..pos]);
        match args.get(i) {
            Some(a) => out.push_str(&a.to_string()),
            None => out.push_str("{}"),
        }
        i += 1;
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

#[macro_export]
macro_rules! tr {
    ($t:literal) => {
        $crate::i18n::text($t).to_string()
    };
    ($t:literal, $($a:expr),+ $(,)?) => {
        $crate::i18n::fill($crate::i18n::text($t), &[$(&$a as &dyn std::fmt::Display),+])
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn catalog_placeholders_match() {
        for (de, en) in crate::i18n_en::EN {
            assert_eq!(de.matches("{}").count(), en.matches("{}").count(), "Platzhalter: {de}");
        }
    }

    #[test]
    fn fill_replaces_in_order() {
        assert_eq!(super::fill("{} von {}", &[&1, &"zwei"]), "1 von zwei");
    }
}
