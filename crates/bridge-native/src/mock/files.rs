//! The files the finder and the viewer read on mock data: the Storefront project's two repositories, Armada's own,
//! and two files of this Mac's home. Edits live in memory; a save is checked against the stamp it was read at.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use gpui::SharedString;

use crate::file_view::files::{self, Body, Copy, CopyChoice, Files, Place, Read, Repository, Root, Saved};

const CART: &str = include_str!("../../fixtures/files/cart.rs");
const README: &str = include_str!("../../fixtures/files/README.md");
const ZSHRC: &str = include_str!("../../fixtures/files/zshrc");

const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="240" viewBox="0 0 240 240">
  <rect x="20" y="20" width="200" height="200" rx="40" fill="#2f6fde"/>
  <path d="M70 90 h100 l-12 70 h-76 z" fill="#ffffff"/>
  <circle cx="92" cy="182" r="12" fill="#ffffff"/>
  <circle cx="148" cy="182" r="12" fill="#ffffff"/>
</svg>
"##;

/// Every file of a repository's checkout, as the finder lists them.
fn listed(repository: &str) -> &'static [&'static str] {
    match repository {
        "sample-web" => &[
            "src/checkout/cart.rs",
            "src/checkout/mod.rs",
            "src/checkout/totals.rs",
            "src/main.rs",
            "src/settings/theme.rs",
            "README.md",
            "docs/checkout.md",
            "public/hero.png",
            "public/logo.svg",
            "Cargo.toml",
        ],
        "sample-api" => &["src/main.rs", "src/pricing/rates.rs", "src/pricing/mod.rs", "src/webhooks.rs", "README.md", "Cargo.toml"],
        "armada" => &["crates/fleet/src/main.rs", "crates/ipc/src/lib.rs", "docs/scope.md", "README.md", "Cargo.toml"],
        _ => &[],
    }
}

/// A file's text in the checkout; none for a picture or a file that is not there.
fn text_of(repository: &str, path: &str) -> Option<String> {
    if !listed(repository).contains(&path) {
        return None;
    }
    Some(match (repository, path) {
        ("sample-web", "src/checkout/cart.rs") => CART.to_string(),
        ("sample-web", "README.md") => README.to_string(),
        ("sample-web", "public/logo.svg") => LOGO.to_string(),
        (_, "Cargo.toml") => format!("[package]\nname = \"{repository}\"\nversion = \"0.4.0\"\nedition = \"2021\"\n\n[dependencies]\nserde = {{ version = \"1\", features = [\"derive\"] }}\ntokio = {{ version = \"1\", features = [\"full\"] }}\n"),
        (_, "src/checkout/mod.rs") => "//! The checkout: the cart and what it costs.\n\npub mod cart;\npub mod totals;\n\npub use cart::{checkout_page, Cart, CheckoutPage};\n".to_string(),
        (_, "src/main.rs") => "use std::net::SocketAddr;\n\n#[tokio::main]\nasync fn main() {\n    let at = SocketAddr::from(([127, 0, 0, 1], 8080));\n    println!(\"listening on {at}\");\n    server::serve(at).await;\n}\n".to_string(),
        (_, path) if path.ends_with(".md") => format!("# {}\n\nWhat this part of {repository} does, and how to run it.\n", path.rsplit('/').next().unwrap_or(path)),
        (_, path) => format!("//! {path}\n\npub fn ready() -> bool {{\n    true\n}}\n"),
    })
}

/// A Job's copy, where it differs from the checkout: the checkout page's Job has taken out the second read of the cart.
fn job_text(job: &str, repository: &str, path: &str) -> Option<String> {
    let text = text_of(repository, path)?;
    if job == "mock-07" && path == "src/checkout/cart.rs" {
        let twice = "    let cart = load_cart(session, store).await?;\n";
        return Some(text.replacen(&format!("{twice}{twice}"), twice, 1));
    }
    Some(text)
}

/// The Mac's own files, by the path led by `~`.
fn mac_text(path: &str) -> Option<String> {
    let path = path.strip_prefix("/Users/user/").map_or_else(|| path.to_string(), |rest| format!("~/{rest}"));
    match path.as_str() {
        "~/.zshrc" => Some(ZSHRC.to_string()),
        "~/.gitconfig" => Some("[user]\n\tname = User\n\temail = user@example.com\n[init]\n\tdefaultBranch = main\n[pull]\n\trebase = true\n".to_string()),
        _ => None,
    }
}

/// The hero picture: flat shapes on a pale ground, drawn once.
fn hero() -> Arc<gpui::Image> {
    static HERO: OnceLock<Arc<gpui::Image>> = OnceLock::new();
    HERO.get_or_init(|| {
        let (width, height) = (960u32, 480u32);
        let picture = image::RgbaImage::from_fn(width, height, |x, y| {
            let (fx, fy) = (x as f32, y as f32);
            let sun = (fx - 720.).powi(2) + (fy - 170.).powi(2) < 90f32.powi(2);
            let hill = fy > 330. - 60. * ((fx / 960.) * std::f32::consts::PI).sin();
            let box_ = (180. ..420.).contains(&fx) && (200. ..360.).contains(&fy);
            image::Rgba(if box_ {
                [47, 111, 222, 255]
            } else if hill {
                [76, 160, 112, 255]
            } else if sun {
                [244, 190, 72, 255]
            } else {
                [236, 241, 248, 255]
            })
        });
        let mut png = Vec::new();
        let _ = picture.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png);
        Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, png))
    })
    .clone()
}

/// The words of a title, joined as a branch names them.
fn slug(title: &str) -> String {
    title.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join("-")
}

/// The mock's answers, with the edits saved this run.
#[derive(Default)]
pub struct MockFiles {
    edits: Mutex<HashMap<(Place, Copy), (String, u64)>>,
}

impl MockFiles {
    fn scenario() -> String {
        super::SCENARIO.lock().map(|named| named.clone()).unwrap_or_default()
    }
}

impl Files for MockFiles {
    fn repositories(&self, project: Option<&str>, lone: Option<&str>) -> Vec<Repository> {
        let named = |id: &str| Repository { id: id.to_string(), name: SharedString::from(id.to_string()) };
        if let Some(project) = project {
            let projects = super::projects();
            if let Some(one) = projects.projects.iter().find(|one| one.id == project) {
                let mut ids: Vec<String> = Vec::new();
                for member in &one.members {
                    let id = member.manifest_id.as_str().to_string();
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                return ids.iter().map(|id| named(id)).collect();
            }
        }
        if let Some(lone) = lone {
            return vec![named(lone)];
        }
        ["armada", "sample-web", "sample-api"].into_iter().map(named).collect()
    }

    // Every path, whatever was typed: the finder's own ranking narrows them.
    fn find(&self, repository: &str, _query: &str) -> Vec<String> {
        listed(repository).iter().map(|path| path.to_string()).collect()
    }

    fn copies(&self, repository: &str) -> Vec<CopyChoice> {
        let mut copies = vec![CopyChoice { copy: Copy::Checkout, branch: "main".into(), job: None }];
        let jobs = super::jobs_of(&Self::scenario()).unwrap_or_default();
        for job in jobs.iter().filter(|job| job.ended_at.is_none() && job.manifest_id.as_ref().is_some_and(|id| id.as_str() == repository)) {
            let title = job.title.clone().unwrap_or_else(|| job.id.as_str().to_string());
            copies.push(CopyChoice { copy: Copy::Job(job.id.as_str().to_string()), branch: format!("armada/{}", slug(&title)).into(), job: Some(title.into()) });
        }
        copies
    }

    fn read(&self, place: &Place, copy: &Copy) -> Option<Read> {
        if let Some((text, stamp)) = self.edits.lock().ok()?.get(&(place.clone(), copy.clone())) {
            return Some(Read { body: Body::Text(text.clone()), stamp: *stamp });
        }
        let text = match (&place.root, copy) {
            (Root::Mac, _) => mac_text(&place.path),
            (Root::Repository(repository), _) if place.path == "public/hero.png" && listed(repository).contains(&"public/hero.png") => {
                return Some(Read { body: Body::Picture(hero()), stamp: 1 });
            }
            (Root::Repository(repository), Copy::Checkout) => text_of(repository, &place.path),
            (Root::Repository(repository), Copy::Job(job)) => job_text(job, repository, &place.path),
        };
        let text = match (text, &place.root) {
            (Some(text), _) => text,
            // The Job panes' and tool calls' scenarios read Armada's files from the panes' own fixture.
            (None, Root::Repository(_)) => match super::repository_file(&place.path)? {
                Ok(text) => text,
                Err(why) => return files::refused_for(&why).map(|said| Read { body: Body::Refused(said), stamp: 1 }),
            },
            (None, Root::Mac) => return None,
        };
        if place.path.ends_with(".svg") {
            return Some(Read { body: Body::Picture(Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Svg, text.into_bytes()))), stamp: 1 });
        }
        Some(Read { body: Body::Text(text), stamp: 1 })
    }

    fn save(&self, place: &Place, copy: &Copy, text: &str, stamp: u64) -> Saved {
        let Ok(mut edits) = self.edits.lock() else { return Saved::Stale };
        let key = (place.clone(), copy.clone());
        let now = edits.get(&key).map_or(1, |(_, stamp)| *stamp);
        if now != stamp {
            return Saved::Stale;
        }
        edits.insert(key, (text.to_string(), now + 1));
        Saved::Kept { stamp: now + 1, told: matches!(copy, Copy::Job(_)) }
    }

    fn start_job(&self, place: &Place) -> Result<SharedString, String> {
        if let Ok(mut edits) = self.edits.lock() {
            edits.remove(&(place.clone(), Copy::Checkout));
        }
        let name = place.path.rsplit('/').next().unwrap_or(&place.path);
        Ok(format!("Edit {name}").into())
    }
}
