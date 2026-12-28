//! Version du programme (`docs/versions.md`) et comparaison avec la dernière
//! publiée sur GitHub.

use std::time::Duration;

use serde_json::Value;

/// Version de `Cargo.toml` : la prochaine, ou celle-ci si elle est publiée.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Commit court, vide sans Git (`build.rs`).
const COMMIT: &str = env!("CRACOTTE_COMMIT");
/// Construit depuis l'étiquette `v` + `VERSION` (`build.rs`).
const RELEASE: bool = !env!("CRACOTTE_RELEASE").is_empty();

/// Dépôt dont les « releases » sont les versions publiées.
pub const REPOSITORY: &str = "https://github.com/my-little-toolbox/cracotte";
const LATEST: &str = "https://api.github.com/repos/my-little-toolbox/cracotte/releases/latest";
/// Se présente à GitHub, qui l'exige ; rien sur l'utilisateur.
pub const USER_AGENT: &str = "Cracotte";

/// Version montrée : `0.2.0`, ou `0.2.0-dev+314c2c0` si elle n'est pas
/// publiée.
pub fn text() -> String {
    shown(VERSION, COMMIT, RELEASE)
}

fn shown(version: &str, commit: &str, release: bool) -> String {
    match (release, commit) {
        (true, _) => version.to_owned(),
        (false, "") => format!("{version}-dev"),
        (false, commit) => format!("{version}-dev+{commit}"),
    }
}

/// Une version, dans l'ordre du versionnage sémantique : `0.2.0-dev` vient
/// avant `0.2.0` ; ce qui suit `+` ne compte pas.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Version {
    numbers: [u64; 3],
    /// Sans `-dev` : après toute version de développement du même numéro.
    published: bool,
    pre: String,
}

impl Version {
    /// `1.2.3`, `v1.2.3`, `1.2.3-dev`, `1.2.3-dev+abc`.
    fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let text = text.split('+').next()?;
        let (core, pre) = match text.split_once('-') {
            Some((_, "")) => return None,
            Some(parts) => parts,
            None => (text, ""),
        };
        let numbers: Option<Vec<u64>> = core.split('.').map(|n| n.parse().ok()).collect();
        Some(Self {
            numbers: numbers?.try_into().ok()?,
            published: pre.is_empty(),
            pre: pre.to_owned(),
        })
    }
}

/// Un fichier d'une version publiée, à télécharger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub url: String,
    /// Empreinte calculée par GitHub à la réception du fichier.
    pub sha256: String,
    pub size: u64,
}

/// Une version plus récente que celle-ci.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newer {
    pub version: String,
    /// Page de la version : nouveautés et fichiers.
    pub page: String,
    /// Le paquet qui remplace ce programme, si la version l'a.
    pub package: Option<Package>,
}

/// Ce que donne la recherche d'une version plus récente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Latest {
    UpToDate,
    Newer(Newer),
    /// Rien n'est encore publié.
    NoRelease,
}

/// Demande à GitHub la dernière version publiée. `package_name` : nom, pour
/// une version, du paquet qui remplace ce programme (`None` : il ne se
/// remplace pas).
pub fn latest(package_name: impl Fn(&str) -> Option<String>) -> Result<Latest, String> {
    // Les essais ne sortent pas de la machine.
    if cfg!(test) {
        return Err("pas de réseau dans les essais".to_owned());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .https_only(true)
        .http_status_as_error(false)
        .build()
        .into();
    let unreachable = |e: ureq::Error| format!("GitHub ne répond pas ({e})");
    let mut response = agent
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(unreachable)?;
    match response.status().as_u16() {
        200 => {}
        404 => return Ok(Latest::NoRelease),
        code => return Err(format!("GitHub répond par l'erreur {code}")),
    }
    let body = response
        .body_mut()
        .with_config()
        .limit(1 << 20)
        .read_to_vec()
        .map_err(unreachable)?;
    let release: Value =
        serde_json::from_slice(&body).map_err(|e| format!("réponse de GitHub illisible ({e})"))?;
    compare(&text(), &release, package_name)
}

/// Ce que la version publiée `release` (réponse de GitHub) est pour la
/// version `running`.
fn compare(
    running: &str,
    release: &Value,
    package_name: impl Fn(&str) -> Option<String>,
) -> Result<Latest, String> {
    let tag = release["tag_name"].as_str().unwrap_or_default();
    let (Some(latest), Some(running)) = (Version::parse(tag), Version::parse(running)) else {
        return Err(format!("numéro de version inconnu : « {tag} »"));
    };
    if latest <= running {
        return Ok(Latest::UpToDate);
    }
    let version = tag.trim_start_matches('v').to_owned();
    let package = package_name(&version).and_then(|name| package(release, &name));
    Ok(Latest::Newer(Newer {
        page: format!("{REPOSITORY}/releases/tag/{tag}"),
        version,
        package,
    }))
}

/// Le fichier `name` de la version, s'il vient bien du dépôt et peut se
/// vérifier.
fn package(release: &Value, name: &str) -> Option<Package> {
    let asset = release["assets"]
        .as_array()?
        .iter()
        .find(|asset| asset["name"] == name)?;
    let url = asset["browser_download_url"].as_str()?;
    url.strip_prefix(REPOSITORY)?
        .strip_prefix("/releases/download/")?;
    Some(Package {
        url: url.to_owned(),
        sha256: asset["digest"]
            .as_str()?
            .strip_prefix("sha256:")?
            .to_owned(),
        size: asset["size"].as_u64()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn only_a_published_build_shows_a_bare_number() {
        assert_eq!(shown("0.2.0", "314c2c0", true), "0.2.0");
        assert_eq!(shown("0.2.0", "314c2c0", false), "0.2.0-dev+314c2c0");
        assert_eq!(shown("0.2.0", "", false), "0.2.0-dev");
        assert!(Version::parse(&text()).is_some());
    }

    #[test]
    fn versions_are_ordered_by_number_then_development_first() {
        assert!(v("0.2.0-dev+abc") < v("0.2.0"));
        assert!(v("0.1.0") < v("0.2.0-dev"));
        assert!(v("0.1.9") < v("0.1.10"));
        assert!(v("0.9.0") < v("1.0.0"));
        assert_eq!(v("v0.2.0"), v("0.2.0+abc"));
        for bad in ["", "1.2", "1.2.3.4", "1.x.3", "1.2.3-", "beta"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    /// Réponse de GitHub, réduite à ce qui est lu.
    fn release(tag: &str) -> Value {
        json!({ "tag_name": tag, "assets": [{
            "name": "c.AppImage",
            "browser_download_url": format!("{REPOSITORY}/releases/download/{tag}/c.AppImage"),
            "size": 12,
            "digest": "sha256:ab",
        }]})
    }

    fn name(_: &str) -> Option<String> {
        Some("c.AppImage".to_owned())
    }

    #[test]
    fn only_a_later_version_is_offered() {
        let compare = |running, tag| compare(running, &release(tag), name);
        let Ok(Latest::Newer(newer)) = compare("0.2.0-dev+abc", "v0.2.0") else {
            panic!("version non proposée");
        };
        assert_eq!(newer.version, "0.2.0");
        assert_eq!(newer.page, format!("{REPOSITORY}/releases/tag/v0.2.0"));
        assert_eq!(newer.package.unwrap().sha256, "ab");
        assert_eq!(compare("0.2.0", "v0.2.0"), Ok(Latest::UpToDate));
        assert_eq!(compare("0.3.0-dev", "v0.2.0"), Ok(Latest::UpToDate));
        assert!(compare("0.2.0", "nightly").is_err());
    }

    #[test]
    fn a_package_must_come_from_the_repository_and_be_verifiable() {
        assert!(package(&release("v1.0.0"), "c.AppImage").is_some());
        assert!(package(&release("v1.0.0"), "autre").is_none());
        let changed = |key: &str, value: Value| {
            let mut release = release("v1.0.0");
            release["assets"][0][key] = value;
            package(&release, "c.AppImage")
        };
        let elsewhere = "https://exemple.fr/releases/download/v1.0.0/c.AppImage";
        assert!(changed("browser_download_url", elsewhere.into()).is_none());
        assert!(changed("digest", Value::Null).is_none());
        assert!(changed("digest", "md5:ab".into()).is_none());
    }
}
