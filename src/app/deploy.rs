//! Mettre un site en ligne (Ctrl+F m, `cracotte --deploy`) : le site est
//! refait à neuf dans un dossier temporaire, puis poussé par `git` sur la
//! branche `gh-pages` du dépôt que donne `@site.deploy` (`site.crac`), d'où
//! GitHub Pages le sert.
//!
//! La branche n'est qu'un résultat : un seul commit, sans historique, qui
//! remplace le précédent. Une branche dont le dernier commit n'est pas de
//! Cracotte (`SUBJECT`) n'est jamais remplacée, et l'envoi échoue si elle a
//! changé entre la vérification et lui (`--force-with-lease`).
//!
//! `git` et l'accès au dépôt (clef SSH…) sont ceux de l'utilisateur ;
//! Cracotte ne voit ni mot de passe ni jeton. Dans l'application, l'envoi a
//! son fil : la fenêtre ne se fige pas.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use cracotte::site::{self, Deployment, Report};

use super::*;

/// Branche que sert GitHub Pages.
pub const BRANCH: &str = "gh-pages";
/// Message des commits : c'est à lui qu'on reconnaît une branche écrite par
/// Cracotte.
const SUBJECT: &str = "Site publié par Cracotte";
/// Protocoles admis : l'adresse vient d'un document, elle ne doit pas
/// pouvoir lancer un programme (`ext::`) ni viser un dossier local.
const PROTOCOLS: &str = "ssh:https";

/// Ce qu'a donné une mise en ligne.
#[derive(Debug)]
pub struct Deployed {
    pub report: Report,
    /// Faux : la branche avait déjà ce contenu, rien n'a été envoyé.
    pub pushed: bool,
    /// La branche vient d'être créée : Pages reste à activer.
    pub first: bool,
}

/// Envoi en cours, dans son fil.
pub(super) struct DeployJob {
    result: Receiver<Result<Deployed, String>>,
    deployment: Deployment,
    /// Un document du site a des modifications non enregistrées.
    dirty: bool,
}

impl CracotteApp {
    /// Ctrl+F m : demande confirmation, l'adresse sous les yeux.
    pub(super) fn ask_deploy(&mut self) {
        if self.deploy_job.is_some() {
            self.message = "Une mise en ligne est déjà en cours.".to_owned();
            return;
        }
        let buffer = self.buffer();
        let root = buffer
            .path
            .as_deref()
            .and_then(Path::parent)
            .and_then(site::find_root);
        let Some(root) = root else {
            self.message = "Pas de site ici : aucun site.crac dans le dossier du document ni au-dessus (Ctrl+H s).".to_owned();
            return;
        };
        match site::deployment(&root) {
            Ok(deployment) => {
                let buffer = buffer.id;
                self.start_prompt(Prompt::Ask(Question::Deploy { buffer, deployment }));
            }
            Err(e) => self.message = format!("Mise en ligne impossible : {e}."),
        }
    }

    /// Réponse `p` : l'envoi commence.
    pub(super) fn start_deploy(&mut self, deployment: Deployment) {
        let theme = self.settings.theme;
        let dirty = self.buffers.iter().any(|b| {
            b.is_dirty()
                && b.path
                    .as_deref()
                    .is_some_and(|p| p.starts_with(&deployment.root))
        });
        let (send, result) = mpsc::channel();
        let job = deployment.clone();
        std::thread::spawn(move || {
            let _ = send.send(deploy(&job, theme));
        });
        self.message = format!("Mise en ligne sur {}…", deployment.remote);
        self.deploy_job = Some(DeployJob {
            result,
            deployment,
            dirty,
        });
    }

    /// À chaque image : l'envoi est-il fini ?
    pub(super) fn poll_deploy(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.deploy_job else {
            return;
        };
        let result = match job.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(TryRecvError::Disconnected) => Err("l'envoi s'est arrêté".to_owned()),
        };
        let Some(job) = self.deploy_job.take() else {
            return;
        };
        match result {
            Ok(done) => {
                self.message = format!(
                    "{} : {} pages{}.",
                    if done.pushed {
                        "Site mis en ligne"
                    } else {
                        "Site déjà à jour en ligne"
                    },
                    done.report.pages,
                    super::publish::warning_count(done.report.warnings.len())
                );
                let doc = super::publish::deploy_document(&done, &job.deployment, job.dirty);
                self.show_report("*Mise en ligne*", doc);
            }
            Err(e) => self.message = format!("Mise en ligne impossible : {e}."),
        }
        ctx.request_repaint();
    }
}

/// Publie le site et pousse le résultat. `theme` : couleurs du site s'il ne
/// choisit pas les siennes.
pub fn deploy(deployment: &Deployment, theme: Theme) -> Result<Deployed, String> {
    deploy_with(deployment, theme, PROTOCOLS)
}

fn deploy_with(deployment: &Deployment, theme: Theme, protocols: &str) -> Result<Deployed, String> {
    let temp = TempDir::new().map_err(|e| format!("dossier temporaire : {e}"))?;
    let out = temp.0.join("site");
    let report = site::build(&deployment.root, &out, theme)?;
    // Les pages sont prêtes : pas de traitement par Jekyll.
    let write = |name: &str, text: String| {
        fs::write(out.join(name), text).map_err(|e| format!("{name} : {e}"))
    };
    write(".nojekyll", String::new())?;
    if let Some(domain) = &deployment.domain {
        write("CNAME", format!("{domain}\n"))?;
    }

    // Le dépôt est hors du site : aucun fichier recopié ne peut le régler.
    let git = Git {
        dir: temp.0.join("git"),
        tree: out,
        protocols,
    };
    let remote = deployment.remote.as_str();
    let reference = format!("refs/heads/{BRANCH}");
    git.run(["init", "--quiet"])?;
    let listed = git.run(["ls-remote", "--", remote, &reference])?;
    // Commit en place ; vide : la branche n'existe pas encore.
    let old = listed
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned();
    if !old.is_empty() {
        git.run([
            "fetch",
            "--quiet",
            "--depth=1",
            "--no-tags",
            "--",
            remote,
            &reference,
        ])?;
        if git.run(["log", "-1", "--format=%s", &old])?.trim() != SUBJECT {
            return Err(format!(
                "la branche {BRANCH} de {remote} n'a pas été écrite par Cracotte, elle n'est pas remplacée ; supprimez-la si elle ne sert plus"
            ));
        }
    }
    // `--force` : même ce qu'ignorent les réglages de l'utilisateur.
    git.run(["add", "--all", "--force", "."])?;
    let tree = git.run(["write-tree"])?.trim().to_owned();
    let same =
        !old.is_empty() && git.run(["rev-parse", &format!("{old}^{{tree}}")])?.trim() == tree;
    if !same {
        let commit = git.run(["commit-tree", &tree, "-m", SUBJECT])?;
        git.run([
            "push",
            "--quiet",
            &format!("--force-with-lease={reference}:{old}"),
            "--",
            remote,
            &format!("{}:{reference}", commit.trim()),
        ])?;
    }
    Ok(Deployed {
        report,
        pushed: !same,
        first: old.is_empty(),
    })
}

/// Le `git` du système, sur un dépôt temporaire.
struct Git<'a> {
    dir: PathBuf,
    tree: PathBuf,
    protocols: &'a str,
}

impl Git<'_> {
    /// Sa sortie, ou ce qu'il reproche.
    fn run<const N: usize>(&self, args: [&str; N]) -> Result<String, String> {
        let output = Process::new("git")
            // Ni crochets de l'utilisateur, ni fins de ligne converties.
            .args(["-c", "core.hooksPath=/dev/null"])
            .args(["-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(&self.tree)
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .env_remove("GIT_NAMESPACE")
            .env("GIT_DIR", &self.dir)
            .env("GIT_WORK_TREE", &self.tree)
            .env("GIT_ALLOW_PROTOCOL", self.protocols)
            // La branche est publique : pas l'adresse de l'utilisateur.
            .envs(["AUTHOR", "COMMITTER"].map(|who| (format!("GIT_{who}_NAME"), "Cracotte")))
            .envs(
                ["AUTHOR", "COMMITTER"]
                    .map(|who| (format!("GIT_{who}_EMAIL"), "cracotte@localhost")),
            )
            // Jamais de question dans un terminal que personne ne regarde :
            // une phrase de passe se demande dans une fenêtre, ou échoue.
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("SSH_ASKPASS_REQUIRE", "force")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => "git n'est pas installé".to_owned(),
                _ => format!("git : {e}"),
            })?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(complaint(&String::from_utf8_lossy(&output.stderr)))
        }
    }
}

/// La ligne qui dit ce qui n'a pas marché, dans la sortie d'erreur de git
/// (et de ssh) : la première, sans les conseils ni les avertissements.
fn complaint(stderr: &str) -> String {
    let line = stderr
        .lines()
        .map(str::trim)
        .find(|line| {
            !line.is_empty()
                && !["hint:", "warning:", "Warning:", "To "]
                    .iter()
                    .any(|p| line.starts_with(p))
        })
        .unwrap_or("échec sans message");
    format!("git : {}", line.trim_end_matches('.'))
}

/// Dossier temporaire, lisible par le seul utilisateur, supprimé à la fin.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path =
            std::env::temp_dir().join(format!("cracotte-deploy-{}-{stamp}", std::process::id()));
        // Échoue si le dossier existe : il n'est jamais celui d'un autre.
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `cracotte --deploy dossier` : met le site en ligne, sans question ni
/// fenêtre. Code de sortie : comme `--site`.
pub fn deploy_from_terminal(src: &OsStr) -> i32 {
    let done = site::deployment(Path::new(src))
        .and_then(|d| deploy(&d, current_theme()).map(|done| (d, done)));
    match done {
        Ok((deployment, done)) => {
            for warning in &done.report.warnings {
                eprintln!("attention : {warning}");
            }
            println!(
                "{} pages, {} sur {} (branche {BRANCH}).",
                done.report.pages,
                if done.pushed {
                    "mises en ligne"
                } else {
                    "déjà à jour"
                },
                deployment.remote
            );
            if let Some(url) = deployment.url() {
                println!("{url}");
            }
            if done.first
                && let Some(settings) = deployment.pages_settings()
            {
                println!("Pour activer GitHub Pages (branche {BRANCH}, / (root)) : {settings}");
            }
            i32::from(!done.report.warnings.is_empty())
        }
        Err(e) => {
            eprintln!("cracotte : {e}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un site de deux pages et un dépôt distant vide, dans un dossier local.
    fn setup() -> (TempDir, Deployment) {
        let temp = TempDir::new().unwrap();
        let root = temp.0.join("src");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("site.crac"), "@title Essai").unwrap();
        fs::write(root.join("index.crac"), "Bonjour.").unwrap();
        fs::write(root.join("autre.crac"), "Autre page.").unwrap();
        let remote = temp.0.join("remote.git");
        shell(&temp.0, &["init", "--quiet", "--bare", "remote.git"]);
        let deployment = Deployment {
            root,
            remote: remote.display().to_string(),
            domain: None,
        };
        (temp, deployment)
    }

    fn shell(dir: &Path, args: &[&str]) -> String {
        let output = Process::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
            .args(["-c", "commit.gpgSign=false"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?} : {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn online(deployment: &Deployment) -> Vec<String> {
        shell(
            Path::new(&deployment.remote),
            &["ls-tree", "-r", "--name-only", BRANCH],
        )
        .lines()
        .map(str::to_owned)
        .collect()
    }

    #[test]
    fn the_branch_holds_the_current_site_only() {
        let (_temp, mut deployment) = setup();
        let send = |d: &Deployment| deploy_with(d, Theme::Emacs, "file").unwrap();
        let done = send(&deployment);
        assert!(done.pushed && done.first);
        assert_eq!(
            online(&deployment),
            [".nojekyll", "autre.html", "index.html", "style.css"]
        );
        // Rien de changé : rien d'envoyé.
        let done = send(&deployment);
        assert!(!done.pushed && !done.first);
        // Une page retirée disparaît, l'historique ne s'allonge pas.
        fs::remove_file(deployment.root.join("autre.crac")).unwrap();
        deployment.domain = Some("exemple.org".to_owned());
        assert!(send(&deployment).pushed);
        assert_eq!(
            online(&deployment),
            [".nojekyll", "CNAME", "index.html", "style.css"]
        );
        let remote = Path::new(&deployment.remote);
        assert_eq!(shell(remote, &["rev-list", "--count", BRANCH]).trim(), "1");
        assert_eq!(
            shell(remote, &["log", "-1", "--format=%an <%ae>", BRANCH]).trim(),
            "Cracotte <cracotte@localhost>"
        );
        // Le dossier du site n'a rien reçu.
        assert!(!deployment.root.join("public").exists());
    }

    #[test]
    fn a_branch_from_elsewhere_is_never_replaced() {
        let (temp, deployment) = setup();
        let other = temp.0.join("other");
        fs::create_dir(&other).unwrap();
        shell(&other, &["init", "--quiet", "-b", BRANCH]);
        fs::write(other.join("precieux.txt"), "à garder").unwrap();
        shell(&other, &["add", "."]);
        shell(&other, &["commit", "--quiet", "-m", "À la main"]);
        shell(&other, &["push", "--quiet", &deployment.remote, BRANCH]);
        let error = deploy_with(&deployment, Theme::Emacs, "file").unwrap_err();
        assert!(error.contains("n'a pas été écrite par Cracotte"), "{error}");
        assert_eq!(online(&deployment), ["precieux.txt"]);
    }

    #[test]
    fn a_local_path_is_refused_by_git_itself() {
        let (_temp, deployment) = setup();
        assert!(deploy(&deployment, Theme::Emacs).is_err());
    }

    #[test]
    fn the_first_real_complaint_is_shown() {
        assert_eq!(
            complaint(
                "Warning: Permanently added 'github.com'.\nERROR: Repository not found.\nfatal: x\n"
            ),
            "git : ERROR: Repository not found"
        );
        assert_eq!(complaint(""), "git : échec sans message");
    }
}
