use std::cmp::Ordering;

pub fn min_by<T>(one: T, other: T, by: impl FnOnce(&T, &T) -> Ordering) -> T {
    if by(&other, &one).is_lt() { other } else { one }
}

pub fn max_by<T>(one: T, other: T, by: impl FnOnce(&T, &T) -> Ordering) -> T {
    if by(&other, &one).is_lt() { one } else { other }
}

pub fn min_by_key<T, K: Ord>(one: T, other: T, mut key: impl FnMut(&T) -> K) -> T {
    if key(&other) < key(&one) { other } else { one }
}

pub fn max_by_key<T, K: Ord>(one: T, other: T, mut key: impl FnMut(&T) -> K) -> T {
    if key(&other) < key(&one) { one } else { other }
}

pub fn minmax<T: Ord>(one: T, other: T) -> [T; 2] {
    if other < one { [other, one] } else { [one, other] }
}

pub fn minmax_by<T>(one: T, other: T, by: impl FnOnce(&T, &T) -> Ordering) -> [T; 2] {
    if by(&other, &one).is_lt() { [other, one] } else { [one, other] }
}

pub fn minmax_by_key<T, K: Ord>(one: T, other: T, mut key: impl FnMut(&T) -> K) -> [T; 2] {
    if key(&other) < key(&one) { [other, one] } else { [one, other] }
}
