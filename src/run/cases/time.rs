use std::{hash::{DefaultHasher, Hash, Hasher}, net::Ipv4Addr, num::NonZeroU8, ops::ControlFlow, path::{Path, PathBuf}, time::Duration};

pub fn lines() -> Vec<String> {
    let d = Duration::from_millis(1500); let path = Path::new("/a/b.tar.gz"); let mut own = PathBuf::from("x"); own.push("y.rs"); own.set_extension("txt");
    let found = (1..10).try_for_each(|it| if it * it > 20 { ControlFlow::Break(it) } else { ControlFlow::Continue(()) });
    vec![
        format!("{:?} {} {} {}", d, d.as_secs(), d.as_millis(), d.as_secs_f32()),
        format!("{:?} {:?} {:?}", d * 2, d + Duration::from_secs(1), d / 3),
        format!("{:?} {} {}", d.checked_sub(Duration::from_secs(9)), d > Duration::ZERO, d.subsec_millis()),
        format!("{:?} {:?} {:?}", Duration::from_secs_f64(0.25), Duration::from_micros(7), d.saturating_sub(Duration::from_secs(9))),
        format!("{:?} {:?} {:?}", path.file_name().unwrap(), path.extension(), path.file_stem().and_then(|it| it.to_str())),
        format!("{:?} {}", path.parent(), own.display().to_string().replace('\\', "/")),
        format!("{:?} {}", NonZeroU8::new(0), NonZeroU8::new(5).unwrap().get()),
        format!("{found:?}"),
        format!("{} {:?}", Ipv4Addr::new(127, 0, 0, 1), "10.0.0.7".parse::<Ipv4Addr>().unwrap().octets()),
    ]
}
