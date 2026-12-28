pub fn must_use<T>(it: T) -> T {
    it
}

pub fn cold_path() {}

pub fn select_unpredictable<T>(is_first: bool, first: T, other: T) -> T {
    if is_first { first } else { other }
}

pub unsafe fn assert_unchecked(_: bool) {}

pub unsafe fn unreachable_unchecked() -> ! {
    panic!("it gets to where it said that it never would")
}
