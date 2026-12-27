//! Width and range of a variable, like the length of a database column.

use crate::eval::V;
use crate::model::{DataType, Variable};

/// Numbers are stored as f64, which is exact up to 15 digits.
const MAX_DIGITS: u32 = 15;
const MAX_CHARACTERS: u32 = 10_000;

/// Problems in the definition itself.
pub fn definition_problem(v: &Variable) -> Option<String> {
    let has_range = v.min.is_some() || v.max.is_some();
    if v.width.is_none() && !has_range {
        return None;
    }
    if v.formula.is_some() {
        return Some("lebar, min, dan maks hanya untuk variabel yang ditanyakan.".into());
    }
    let number = matches!(v.data_type, DataType::Integer | DataType::Decimal);
    if has_range && !number {
        return Some("min dan maks hanya untuk tipe bulat dan desimal.".into());
    }
    if let (Some(min), Some(max)) = (v.min, v.max)
        && min > max
    {
        return Some(format!("min {min} lebih besar dari maks {max}."));
    }
    let width = v.width?;
    match (&v.data_type, v.decimals) {
        (DataType::Text, None) => (width == 0 || width > MAX_CHARACTERS)
            .then(|| format!("Lebar teks harus 1 sampai {MAX_CHARACTERS}.")),
        (DataType::Integer, None) => (width == 0 || width > MAX_DIGITS)
            .then(|| format!("Lebar bulat harus 1 sampai {MAX_DIGITS}.")),
        (DataType::Decimal, Some(decimals)) => {
            (width == 0 || width > MAX_DIGITS || decimals > width).then(|| {
                format!(
                    "Lebar desimal harus 1 sampai {MAX_DIGITS} angka, dan angka di belakang koma tidak boleh melebihinya."
                )
            })
        }
        (DataType::Decimal, None) => {
            Some("Tulis lebar desimal sebagai jumlah angka dan angka di belakang koma, misalnya lebar 8,2.".into())
        }
        (DataType::Text | DataType::Integer, Some(_)) => {
            Some("Angka di belakang koma hanya untuk tipe desimal.".into())
        }
        _ => Some("lebar hanya untuk tipe teks, bulat, dan desimal.".into()),
    }
}

/// Why an answer does not fit, if it does not.
pub(crate) fn answer_problem(v: &Variable, value: &V) -> Option<String> {
    match value {
        V::Text(text) => {
            let width = v.width?;
            (text.chars().count() > width as usize).then(|| format!("Paling banyak {width} huruf."))
        }
        V::Num(n) => {
            let below = v.min.is_some_and(|min| *n < min);
            let above = v.max.is_some_and(|max| *n > max);
            if below || above {
                return Some(match (v.min, v.max) {
                    (Some(min), Some(max)) => {
                        format!("Isi angka {} sampai {}.", show(min), show(max))
                    }
                    (Some(min), None) => format!("Isi angka paling sedikit {}.", show(min)),
                    (_, max) => {
                        format!("Isi angka paling banyak {}.", show(max.unwrap_or_default()))
                    }
                });
            }
            let width = v.width?;
            let decimals = v.decimals.unwrap_or(0);
            // Display never uses an exponent, so the digits can be counted.
            let text = n.abs().to_string();
            let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
            let whole = whole.trim_start_matches('0').len();
            if whole <= (width - decimals) as usize && fraction.len() <= decimals as usize {
                None
            } else if decimals == 0 {
                Some(format!("Paling banyak {width} angka."))
            } else {
                Some(format!(
                    "Paling banyak {} angka sebelum koma dan {decimals} angka sesudahnya.",
                    width - decimals
                ))
            }
        }
        _ => None,
    }
}

/// A number as written in Indonesian, for example `2.000.000` and `0,5`.
fn show(n: f64) -> String {
    let text = n.abs().to_string();
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let mut out = String::from(if n < 0.0 { "-" } else { "" });
    for (at, digit) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at).is_multiple_of(3) {
            out.push('.');
        }
        out.push(digit);
    }
    if !fraction.is_empty() {
        out.push(',');
        out.push_str(fraction);
    }
    out
}

/// Whether answers that used to fit may no longer fit.
pub fn narrower(before: &Variable, after: &Variable) -> bool {
    let whole = |v: &Variable| v.width.map(|w| w.saturating_sub(v.decimals.unwrap_or(0)));
    let less =
        |old: Option<u32>, new: Option<u32>| new.is_some_and(|new| old.is_none_or(|old| new < old));
    less(whole(before), whole(after))
        || less(before.decimals, after.decimals)
        || after
            .min
            .is_some_and(|new| before.min.is_none_or(|old| new > old))
        || after
            .max
            .is_some_and(|new| before.max.is_none_or(|old| new < old))
}
