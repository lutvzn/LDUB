//! Command line shared by the three apps.
//!
//! ```text
//! ldub-<toolkit> [--page ID] [--events PATH] [--quit-after SECONDS]
//! ```
//! Without `--page` the app starts interactive on Baseline. With `--page` it runs
//! automated: the same shell opens with only that page mounted.

use crate::Page;
use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct Args {
    pub page: Option<Page>,
    /// Where to flush buffered frame and checkpoint events when quitting.
    pub events: Option<PathBuf>,
    /// Quit this many seconds after the app reported ready.
    pub quit_after: Option<f64>,
}

impl Args {
    /// The controls and list scripts run only when automated; interactive mode
    /// leaves them to the pointer and keyboard.
    pub fn automated(&self) -> bool {
        self.page.is_some()
    }

    pub fn start_page(&self) -> Page {
        self.page.unwrap_or(Page::Baseline)
    }

    /// Parse from `std::env::args()`, exiting with usage on errors.
    pub fn from_env() -> Args {
        match Args::parse(std::env::args().skip(1)) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("{e}\nusage: [--page ID] [--events PATH] [--quit-after SECONDS]");
                eprintln!("pages: {}", Page::ALL.map(|p| p.id()).join(", "));
                std::process::exit(2);
            }
        }
    }

    pub fn parse(it: impl IntoIterator<Item = String>) -> Result<Args, String> {
        let mut a = Args::default();
        let mut it = it.into_iter();
        while let Some(flag) = it.next() {
            let mut value = || it.next().ok_or(format!("{flag} needs a value"));
            match flag.as_str() {
                "--page" => {
                    let v = value()?;
                    a.page = Some(Page::from_id(&v).ok_or(format!("unknown page {v}"))?);
                }
                "--events" => a.events = Some(value()?.into()),
                "--quit-after" => {
                    let v = value()?;
                    let s: f64 = v.parse().map_err(|_| format!("bad seconds {v}"))?;
                    if !(s.is_finite() && s > 0.0) {
                        return Err(format!("bad seconds {v}"));
                    }
                    a.quit_after = Some(s);
                }
                other => return Err(format!("unknown argument {other}")),
            }
        }
        Ok(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interactive_mode_leaves_user_driven_pages_alone() {
        let interactive = Args::default();
        assert!(!interactive.automated());
        assert!(Args { page: Some(Page::Dashboard), ..Args::default() }.automated());
    }

    #[test]
    fn parses_all_flags() {
        let a = Args::parse(
            ["--page", "dashboard", "--events", "/tmp/e", "--quit-after", "46"].map(String::from),
        )
        .unwrap();
        assert_eq!(a.page, Some(Page::Dashboard));
        assert_eq!(a.quit_after, Some(46.0));
        assert!(Args::parse(["--page".to_string(), "nope".into()]).is_err());
        assert!(Args::parse(["--quit-after".to_string(), "-1".into()]).is_err());
    }
}
