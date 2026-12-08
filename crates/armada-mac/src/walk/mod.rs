//! The Mac app's native walk entry points. Fleet owns building and opening the executable.

mod headless;
mod review;
#[cfg(test)]
mod tests;

use std::{io::Write, path::Path};

pub const HOME: &str = "mac-home-fixture";
const STEPS: &[&str] = &[
    "Look across the workspace, Posts and Next sitting.",
    "Hover over Open sitting.",
    "Open the Sitting from Home.",
    "Return to the same Home.",
    "Tab to Open sitting.",
    "Press Enter to open the Sitting.",
];

pub fn run_if_requested() -> Option<i32> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.as_slice() == ["--list-walks"] {
        // Fleet reads these names from stdout as command output.
        let status = match writeln!(std::io::stdout().lock(), "{HOME}") {
            Ok(()) => 0,
            Err(why) => {
                crate::log::warn("the Mac walk list could not be written", [("why", why.to_string().into())]);
                2
            }
        };
        return Some(status);
    }
    if !args.iter().any(|arg| arg == "--walk") {
        return None;
    }
    let value = |flag: &str| {
        args.iter().position(|arg| arg == flag).and_then(|at| args.get(at + 1))
            .filter(|value| !value.starts_with("--")).map(String::as_str)
    };
    let result = if value("--walk") != Some(HOME) {
        Err("the Mac app has no walk with that name".to_string())
    } else if args.iter().any(|arg| arg == "--check") {
        match (value("--shots"), value("--against"), value("--out")) {
            (Some(shots), None, None) => headless::play(Path::new(shots), None),
            (Some(shots), Some(against), Some(out)) => {
                headless::play(Path::new(shots), Some((Path::new(against), Path::new(out))))
            }
            _ => Err("a Mac walk check needs --shots, and --against and --out go together".into()),
        }
    } else {
        let session = match (value("--job"), value("--url"), value("--fleet-port")) {
            (None, None, None) => Ok(None),
            (Some(job), Some(url), Some(port)) => port.parse::<u16>()
                .map(|port| Some(review::Session { job: job.into(), url: url.into(), port }))
                .map_err(|_| "the Fleet port must be a number".into()),
            _ => Err("a hosted Mac walk needs --job, --url and --fleet-port".into()),
        };
        session.map(|session| { review::open(session); 0 })
    };
    Some(result.unwrap_or_else(|why| {
        crate::log::warn("the Mac walk could not run", [("why", why.into())]);
        2
    }))
}

fn viewport() -> gpui::Size<gpui::Pixels> {
    let look = crate::home_fixture::review_size();
    gpui::size(look.0, look.1)
}
