//! Laravel's `MessageSelector`: choosing a plural form for a count.

/// Chooses the form of `line` that matches `number` in `locale`, the way Laravel's
/// `MessageSelector` does.
///
/// An explicit condition such as `{0}`, `{1.3}`, `[1,9]`, or `[4,*]` wins first. Otherwise the
/// locale's plural index chooses a plain form, falling back to the first form when there are
/// fewer forms than the index needs.
pub(crate) fn choose(line: &str, number: f64, locale: &str) -> String {
    let segments: Vec<&str> = line.split('|').collect();

    if let Some(value) = extract(&segments, number) {
        return value.trim().to_owned();
    }

    let plain: Vec<&str> = segments.iter().map(|segment| strip(segment)).collect();

    let index = plural_index(locale, number);
    if plain.len() == 1 || index >= plain.len() {
        return plain[0].to_owned();
    }

    plain[index].to_owned()
}

/// A condition parsed from the start of a segment.
struct Condition<'a> {
    condition: &'a str,
    rest: &'a str,
}

/// Returns the text after the first segment whose inline condition matches `number`.
fn extract<'a>(segments: &[&'a str], number: f64) -> Option<&'a str> {
    segments.iter().find_map(|segment| {
        let parsed = condition(segment)?;
        matches(parsed.condition, number).then_some(parsed.rest)
    })
}

/// Removes an inline condition from the start of a segment.
fn strip(segment: &str) -> &str {
    condition(segment).map_or(segment, |parsed| parsed.rest)
}

/// Parses an inline condition at the start of a segment, such as `{0}`, `{1.3}`, `[1,9]`, or
/// `[4,*]`.
fn condition(segment: &str) -> Option<Condition<'_>> {
    let bytes = segment.as_bytes();
    let mut index = 0;

    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }

    if !matches!(bytes.get(index), Some(b'{' | b'[')) {
        return None;
    }
    index += 1;

    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    let start = index;

    while bytes.get(index).is_some_and(|byte| is_condition_byte(*byte)) {
        index += 1;
    }
    let end = index;

    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    if !matches!(bytes.get(index), Some(b'}' | b']')) {
        return None;
    }

    Some(Condition {
        condition: &segment[start..end],
        rest: &segment[index + 1..],
    })
}

/// Whether `byte` may appear in an explicit condition, such as `-1`, `1.3`, or `4,*`.
const fn is_condition_byte(byte: u8) -> bool {
    byte.is_ascii_digit()
        || matches!(
            byte,
            b'-' | b'?' | b'|' | b'*' | b',' | b'.' | b' ' | b'\t' | b'\n' | b'\r' | 0x0c
        )
}

/// Whether an explicit condition matches `number`.
fn matches(condition: &str, number: f64) -> bool {
    match condition.split_once(',') {
        Some((from, to)) => {
            let from = from.trim();
            let to = to.trim();

            (to == "*" && number >= parse(from))
                || (from == "*" && number <= parse(to))
                || (from != "*" && to != "*" && number >= parse(from) && number <= parse(to))
        }
        None => parse(condition) == number,
    }
}

/// Parses a condition bound. A malformed bound becomes `NaN`, so it never matches.
fn parse(value: &str) -> f64 {
    value.trim().parse().unwrap_or(f64::NAN)
}

/// Returns the index of the plural form for `number` in `locale`, ported from Laravel's
/// `MessageSelector::getPluralIndex`.
///
/// Locales use an underscore between the language and the region, such as `zh_HK`; a hyphen is
/// accepted too. Unknown locales use the first form.
pub(crate) fn plural_index(locale: &str, number: f64) -> usize {
    let n = number.abs();
    let i = n as i64;

    let locale = locale.replace('-', "_");

    match locale.as_str() {
        "az" | "az_AZ" | "bo" | "bo_CN" | "bo_IN" | "dz" | "dz_BT" | "id" | "id_ID" | "ja" | "ja_JP" | "jv" | "ka"
        | "ka_GE" | "km" | "km_KH" | "kn" | "kn_IN" | "ko" | "ko_KR" | "ms" | "ms_MY" | "th" | "th_TH" | "tr"
        | "tr_CY" | "tr_TR" | "vi" | "vi_VN" | "zh" | "zh_CN" | "zh_HK" | "zh_SG" | "zh_TW" => 0,
        "af" | "af_ZA" | "bn" | "bn_BD" | "bn_IN" | "bg" | "bg_BG" | "ca" | "ca_AD" | "ca_ES" | "ca_FR" | "ca_IT"
        | "da" | "da_DK" | "de" | "de_AT" | "de_BE" | "de_CH" | "de_DE" | "de_LI" | "de_LU" | "el" | "el_CY"
        | "el_GR" | "en" | "en_AG" | "en_AU" | "en_BW" | "en_CA" | "en_DK" | "en_GB" | "en_HK" | "en_IE" | "en_IN"
        | "en_NG" | "en_NZ" | "en_PH" | "en_SG" | "en_US" | "en_ZA" | "en_ZM" | "en_ZW" | "eo" | "eo_US" | "es"
        | "es_AR" | "es_BO" | "es_CL" | "es_CO" | "es_CR" | "es_CU" | "es_DO" | "es_EC" | "es_ES" | "es_GT"
        | "es_HN" | "es_MX" | "es_NI" | "es_PA" | "es_PE" | "es_PR" | "es_PY" | "es_SV" | "es_US" | "es_UY"
        | "es_VE" | "et" | "et_EE" | "eu" | "eu_ES" | "eu_FR" | "fa" | "fa_IR" | "fi" | "fi_FI" | "fo" | "fo_FO"
        | "fur" | "fur_IT" | "fy" | "fy_DE" | "fy_NL" | "gl" | "gl_ES" | "gu" | "gu_IN" | "ha" | "ha_NG" | "he"
        | "he_IL" | "hu" | "hu_HU" | "is" | "is_IS" | "it" | "it_CH" | "it_IT" | "ku" | "ku_TR" | "lb" | "lb_LU"
        | "ml" | "ml_IN" | "mn" | "mn_MN" | "mr" | "mr_IN" | "nah" | "nb" | "nb_NO" | "ne" | "ne_NP" | "nl"
        | "nl_AW" | "nl_BE" | "nl_NL" | "nn" | "nn_NO" | "no" | "om" | "om_ET" | "om_KE" | "or" | "or_IN" | "pa"
        | "pa_IN" | "pa_PK" | "pap" | "pap_AN" | "pap_AW" | "pap_CW" | "ps" | "ps_AF" | "pt" | "pt_BR" | "pt_PT"
        | "so" | "so_DJ" | "so_ET" | "so_KE" | "so_SO" | "sq" | "sq_AL" | "sq_MK" | "sv" | "sv_FI" | "sv_SE" | "sw"
        | "sw_KE" | "sw_TZ" | "ta" | "ta_IN" | "ta_LK" | "te" | "te_IN" | "tk" | "tk_TM" | "ur" | "ur_IN" | "ur_PK"
        | "zu" | "zu_ZA" => {
            if n == 1.0 {
                0
            } else {
                1
            }
        }
        "am" | "am_ET" | "bh" | "fil" | "fil_PH" | "fr" | "fr_BE" | "fr_CA" | "fr_CH" | "fr_FR" | "fr_LU" | "gun"
        | "hi" | "hi_IN" | "hy" | "hy_AM" | "ln" | "ln_CD" | "mg" | "mg_MG" | "nso" | "nso_ZA" | "ti" | "ti_ER"
        | "ti_ET" | "wa" | "wa_BE" | "xbr" => {
            if n == 0.0 || n == 1.0 {
                0
            } else {
                1
            }
        }
        "be" | "be_BY" | "bs" | "bs_BA" | "hr" | "hr_HR" | "ru" | "ru_RU" | "ru_UA" | "sr" | "sr_ME" | "sr_RS"
        | "uk" | "uk_UA" => {
            if i % 10 == 1 && i % 100 != 11 {
                0
            } else if i % 10 >= 2 && i % 10 <= 4 && !(i % 100 >= 10 && i % 100 < 20) {
                1
            } else {
                2
            }
        }
        "cs" | "cs_CZ" | "sk" | "sk_SK" => {
            if n == 1.0 {
                0
            } else if (2.0..=4.0).contains(&n) {
                1
            } else {
                2
            }
        }
        "ga" | "ga_IE" => {
            if n == 1.0 {
                0
            } else if n == 2.0 {
                1
            } else {
                2
            }
        }
        "lt" | "lt_LT" => {
            if i % 10 == 1 && i % 100 != 11 {
                0
            } else if i % 10 >= 2 && !(i % 100 >= 10 && i % 100 < 20) {
                1
            } else {
                2
            }
        }
        "sl" | "sl_SI" => {
            if i % 100 == 1 {
                0
            } else if i % 100 == 2 {
                1
            } else if i % 100 == 3 || i % 100 == 4 {
                2
            } else {
                3
            }
        }
        "mk" | "mk_MK" => {
            if i % 10 == 1 {
                0
            } else {
                1
            }
        }
        "mt" | "mt_MT" => {
            if n == 1.0 {
                0
            } else if n == 0.0 || (i % 100 > 1 && i % 100 < 11) {
                1
            } else if i % 100 > 10 && i % 100 < 20 {
                2
            } else {
                3
            }
        }
        "lv" | "lv_LV" => {
            if n == 0.0 {
                0
            } else if i % 10 == 1 && i % 100 != 11 {
                1
            } else {
                2
            }
        }
        "pl" | "pl_PL" => {
            if n == 1.0 {
                0
            } else if i % 10 >= 2 && i % 10 <= 4 && !(i % 100 >= 12 && i % 100 <= 14) {
                1
            } else {
                2
            }
        }
        "cy" | "cy_GB" => {
            if n == 1.0 {
                0
            } else if n == 2.0 {
                1
            } else if n == 8.0 || n == 11.0 {
                2
            } else {
                3
            }
        }
        "ro" | "ro_RO" => {
            if n == 1.0 {
                0
            } else if n == 0.0 || (i % 100 > 0 && i % 100 < 20) {
                1
            } else {
                2
            }
        }
        "ar" | "ar_AE" | "ar_BH" | "ar_DZ" | "ar_EG" | "ar_IN" | "ar_IQ" | "ar_JO" | "ar_KW" | "ar_LB" | "ar_LY"
        | "ar_MA" | "ar_OM" | "ar_QA" | "ar_SA" | "ar_SD" | "ar_SS" | "ar_SY" | "ar_TN" | "ar_YE" => {
            if n == 0.0 {
                0
            } else if n == 1.0 {
                1
            } else if n == 2.0 {
                2
            } else if i % 100 >= 3 && i % 100 <= 10 {
                3
            } else if i % 100 >= 11 && i % 100 <= 99 {
                4
            } else {
                5
            }
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{choose, plural_index};

    #[test]
    fn explicit_conditions_and_plain_forms_follow_laravel() {
        let cases = [
            ("first", 1.0, "first"),
            ("first", 10.0, "first"),
            ("first|second", 1.0, "first"),
            ("first|second", 10.0, "second"),
            ("first|second", 0.0, "second"),
            ("{0}  first|{1}second", 0.0, "first"),
            ("{1}first|{2}second", 1.0, "first"),
            ("{1}first|{2}second", 2.0, "second"),
            ("{2}first|{1}second", 2.0, "first"),
            ("{9}first|{10}second", 0.0, "second"),
            ("{9}first|{10}second", 1.0, "first"),
            ("{0}|{1}second", 0.0, ""),
            ("{0}first|{1}", 1.0, ""),
            ("{1.3}first|{2.3}second", 0.3, "second"),
            ("{1.3}first|{2.3}second", 1.3, "first"),
            ("{1.3}first|{2.3}second", 2.3, "second"),
            ("{1}first\n            line|{2}second", 1.0, "first\n            line"),
            ("{1}first \n            line|{2}second", 1.0, "first \n            line"),
            ("{0}  first|[1,9]second", 0.0, "first"),
            ("{0}first|[1,9]second", 1.0, "second"),
            ("{0}first|[1,9]second", 10.0, "second"),
            ("{0}first|[2,9]second", 1.0, "first"),
            ("[4,*]first|[1,3]second", 1.0, "second"),
            ("[4,*]first|[1,3]second", 100.0, "first"),
            ("[1,5]first|[6,10]second", 7.0, "second"),
            ("[*,4]first|[5,*]second", 1.0, "first"),
            ("[5,*]first|[*,4]second", 1.0, "second"),
            ("[5,*]first|[*,4]second", 0.0, "second"),
            ("{0}first|[1,3]second|[4,*]third", 0.0, "first"),
            ("{0}first|[1,3]second|[4,*]third", 1.0, "second"),
            ("{0}first|[1,3]second|[4,*]third", 9.0, "third"),
            ("[*,-1]first|{0}second|[1,*]third", -4.0, "first"),
            ("[*,-1] first|{0} second|[1,*] third", -4.0, "first"),
            ("[*,-1]first|{0}second|[1,*]third", 0.0, "second"),
            ("[*,-1] first|{0} second|[1,*] third", 0.0, "second"),
            ("[*,-1]first|{0}second|[1,*]third", 9.0, "third"),
            ("[-5,-1]first|{0}second|[1,*]third", -4.0, "first"),
            ("first|second|third", 1.0, "first"),
            ("first|second|third", 9.0, "second"),
            ("first|second|third", 0.0, "second"),
            ("{0}  first | { 1 } second", 0.0, "first"),
            ("{0}  first | { 1 } second", 1.0, "second"),
            ("[4,*]first | [1,3]second", 100.0, "first"),
            ("[4,*]first | [1,3]second", 1.0, "second"),
            (
                "[first](//example.com)|[second](//test.com)",
                1.0,
                "[first](//example.com)",
            ),
            (
                "[first](//example.com)|[second](//test.com)",
                2.0,
                "[second](//test.com)",
            ),
            (
                "{0}[first](//example.com)|{1}[second](//test.com)",
                0.0,
                "[first](//example.com)",
            ),
            (
                "{0}[first](//example.com)|{1}[second](//test.com)",
                1.0,
                "[second](//test.com)",
            ),
            (
                "{0}[first](//example.com)|[2,*][second](//test.com)",
                0.0,
                "[first](//example.com)",
            ),
            (
                "{0}[first](//example.com)|[2,*][second](//test.com)",
                1.0,
                "[first](//example.com)",
            ),
            (
                "{0}[first](//example.com)|[2,*][second](//test.com)",
                10.0,
                "[second](//test.com)",
            ),
            (
                "{0}[first](//example.com)|{2.3}[second](//test.com)",
                0.0,
                "[first](//example.com)",
            ),
            (
                "{0}[first](//example.com)|{2.3}[second](//test.com)",
                1.0,
                "[first](//example.com)",
            ),
            (
                "{0}[first](//example.com)|{2.3}[second](//test.com)",
                2.3,
                "[second](//test.com)",
            ),
        ];

        for (line, number, want) in cases {
            assert_eq!(choose(line, number, "en"), want, "choose({line:?}, {number}, en)");
        }
    }

    #[test]
    fn floats_and_negative_numbers_follow_the_plural_rule() {
        assert_eq!(choose("singular|plural", 0.5, "en"), "plural");
        assert_eq!(choose("{0} zero|{1} one|[2,*] many", 2.75, "pl"), "many");

        let cases = [
            ("item|items", -1.0, "en", "item"),
            ("item|items", -2.0, "en", "items"),
            ("файл|файла|файлов", -1.0, "ru", "файл"),
            ("файл|файла|файлов", -2.0, "ru", "файла"),
            ("файл|файла|файлов", -5.0, "ru", "файлов"),
            ("файл|файла|файлов", -21.0, "ru", "файл"),
            ("{-1} minus one|[*,*] other", -1.0, "en", "minus one"),
            ("item|items", -3.0, "en", "items"),
        ];

        for (line, number, locale, want) in cases {
            assert_eq!(
                choose(line, number, locale),
                want,
                "choose({line:?}, {number}, {locale})"
            );
        }
    }

    #[test]
    fn the_plural_index_table_matches_laravel() {
        let cases = [
            ("zh", 1.0, 0),
            ("zh", 5.0, 0),
            ("zh_HK", 5.0, 0),
            ("en", 1.0, 0),
            ("en", 2.0, 1),
            ("ru", 1.0, 0),
            ("ru", 2.0, 1),
            ("ru", 5.0, 2),
            ("ru", 21.0, 0),
            ("pl", 1.0, 0),
            ("pl", 3.0, 1),
            ("pl", 12.0, 2),
            ("fr", 0.0, 0),
            ("fr", 2.0, 1),
            ("ar", 0.0, 0),
            ("ar", 3.0, 3),
        ];

        for (locale, number, want) in cases {
            assert_eq!(plural_index(locale, number), want, "plural_index({locale:?}, {number})");
        }
    }
}
