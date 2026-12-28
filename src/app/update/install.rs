//! Remplace l'AppImage du programme par celle d'une version plus récente.
//!
//! Le paquet est reçu, vérifié et écrit dans un dossier de travail à côté du
//! programme, puis prend sa place par un renommage : une erreur ou une
//! interruption laisse le programme tel qu'il était. Celui qui tourne
//! continue jusqu'à son redémarrage.

use std::fs;
use std::io::{Read, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use sha2::{Digest as _, Sha256};

use crate::app::version::{Package, USER_AGENT};

/// Taille admise d'un paquet (une AppImage fait quelques dizaines de Mo).
const MAX_SIZE: u64 = 256 * 1024 * 1024;
/// Début du nom du dossier de travail.
const WORK_PREFIX: &str = ".cracotte-update-";
/// Au-delà de cet âge, un dossier de travail est un reste.
const STALE: Duration = Duration::from_secs(3600);

/// L'AppImage d'où tourne ce programme. `None` : compilé depuis les sources
/// ou installé par `install.sh`, qui seul sait le mettre à jour.
pub fn running_appimage() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    let exe = std::env::current_exe().ok()?;
    find(&exe, var("APPIMAGE"), var("APPDIR"))
}

/// Les variables s'héritent : celles d'une autre AppImage, d'où Cracotte
/// aurait été lancé, ne comptent pas.
fn find(exe: &Path, appimage: Option<PathBuf>, appdir: Option<PathBuf>) -> Option<PathBuf> {
    exe.starts_with(appdir?).then_some(appimage?)
}

/// Nom du paquet, tel que le donne `packaging/linux/appimage/build.sh`.
pub fn package_name(version: &str) -> String {
    format!(
        "cracotte-{version}-linux-{}.AppImage",
        std::env::consts::ARCH
    )
}

/// Télécharge `package` et le met à la place de `program`. `progress` reçoit
/// le pourcentage reçu.
pub fn install(program: &Path, package: &Package, progress: impl Fn(u8)) -> Result<(), String> {
    install_from(program, package, || download(&package.url), progress)
}

fn download(url: &str) -> Result<Box<dyn Read>, String> {
    // Les essais ne sortent pas de la machine.
    if cfg!(test) {
        return Err("pas de réseau dans les essais".to_owned());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        // Même par une connexion lente.
        .timeout_recv_body(Some(Duration::from_secs(3600)))
        .https_only(true)
        .build()
        .into();
    let response = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(unreachable)?;
    let body = response.into_body().into_with_config().limit(MAX_SIZE);
    Ok(Box::new(body.reader()))
}

fn unreachable(e: impl std::fmt::Display) -> String {
    format!("GitHub ne répond pas ({e})")
}

fn install_from(
    program: &Path,
    package: &Package,
    source: impl FnOnce() -> Result<Box<dyn Read>, String>,
    progress: impl Fn(u8),
) -> Result<(), String> {
    // D'abord : ne pas télécharger pour rien.
    let work = WorkDir::new(program)?;
    let bytes = receive(&mut *source()?, package.size, progress)?;
    if sha256(&bytes) != package.sha256 {
        return Err("le paquet reçu est abîmé, le programme n'a pas changé".to_owned());
    }
    let new = work.0.join("new");
    write_program(&new, &bytes)
        .and_then(|()| fs::rename(&new, program))
        .map_err(|e| format!("{} ne peut pas être remplacé ({e})", program.display()))
}

fn receive(from: &mut dyn Read, size: u64, progress: impl Fn(u8)) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let n = from.read(&mut buffer).map_err(unreachable)?;
        if n == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&buffer[..n]);
        progress((bytes.len() as u64 * 100 / size.max(1)).min(100) as u8);
    }
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn write_program(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.set_permissions(fs::Permissions::from_mode(0o755))?;
    // Sur le disque avant de prendre la place du programme.
    file.sync_all()
}

/// Dossier à côté du programme, donc sur le même disque ; retiré à la fin.
struct WorkDir(PathBuf);

impl WorkDir {
    fn new(program: &Path) -> Result<Self, String> {
        let parent = program.parent().unwrap_or(Path::new("."));
        let dir = parent.join(format!("{WORK_PREFIX}{}", std::process::id()));
        fs::create_dir(&dir)
            .map_err(|e| format!("impossible d'écrire dans {} ({e})", parent.display()))?;
        Ok(Self(dir))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Au lancement, dans un fil : retire ce qu'a laissé une mise à jour
/// interrompue par la fin du programme.
pub fn clean() {
    if let Some(program) = running_appimage() {
        std::thread::spawn(move || {
            if let Some(dir) = program.parent() {
                clean_dir(dir, STALE);
            }
        });
    }
}

fn clean_dir(dir: &Path, age: Duration) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(WORK_PREFIX);
        // Pas celui d'une autre fenêtre en train de se mettre à jour.
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|e| e >= age));
        if ours && old {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Lance l'AppImage `program` sur `documents`. Une AppImage reste montée tant
/// qu'un programme tient un tube hérité d'elle : la nouvelle ne doit pas
/// retenir l'ancienne.
pub fn restart_command(program: &Path, documents: &[PathBuf]) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "exec 3>&- 4>&- 5>&- 6>&- 7>&- 8>&- 9>&-; exec \"$0\" \"$@\"",
        ])
        .arg(program)
        .args(documents);
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io::Cursor;

    struct Temp(PathBuf);

    impl Temp {
        /// Un dossier avec une « AppImage » dedans.
        fn new(name: &str) -> (Self, PathBuf) {
            let dir =
                std::env::temp_dir().join(format!("cracotte-maj-{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            let program = dir.join("c.AppImage");
            fs::write(&program, "ancienne").unwrap();
            (Self(dir), program)
        }

        fn names(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).unwrap();
            entries
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect()
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn package(bytes: &[u8]) -> Package {
        Package {
            url: String::new(),
            sha256: sha256(bytes),
            size: bytes.len() as u64,
        }
    }

    fn source(bytes: &[u8]) -> Result<Box<dyn Read>, String> {
        Ok(Box::new(Cursor::new(bytes.to_vec())))
    }

    #[test]
    fn only_a_running_appimage_is_replaced() {
        let find = |exe: &str, image: Option<&str>, dir: Option<&str>| {
            find(Path::new(exe), image.map(Into::into), dir.map(Into::into))
        };
        let (image, dir) = (Some("/home/a/c.AppImage"), Some("/tmp/.mount_c"));
        assert_eq!(
            find("/tmp/.mount_c/usr/bin/cracotte", image, dir),
            Some("/home/a/c.AppImage".into())
        );
        // Installé par install.sh, seul ou lancé depuis une autre AppImage.
        assert_eq!(find("/home/a/.local/bin/cracotte", None, None), None);
        assert_eq!(find("/home/a/.local/bin/cracotte", image, dir), None);
    }

    /// Le changer empêcherait les versions déjà installées de se mettre à
    /// jour.
    #[test]
    fn the_package_has_the_name_given_by_the_packaging() {
        let arch = std::env::consts::ARCH;
        assert_eq!(
            package_name("0.2.0"),
            format!("cracotte-0.2.0-linux-{arch}.AppImage")
        );
        let script = include_str!("../../../packaging/linux/appimage/build.sh");
        assert!(script.contains("cracotte-$version-linux-$arch.AppImage"));
    }

    #[test]
    fn the_program_is_replaced_and_nothing_is_left_behind() {
        let (temp, program) = Temp::new("remplace");
        let new = vec![7; 200_000];
        let last = Cell::new(0);
        install_from(&program, &package(&new), || source(&new), |p| last.set(p)).unwrap();
        assert_eq!(fs::read(&program).unwrap(), new);
        assert_eq!(last.get(), 100);
        assert_eq!(temp.names(), ["c.AppImage"]);
        let mode = fs::metadata(&program).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[test]
    fn the_program_stays_when_anything_goes_wrong() {
        let (temp, program) = Temp::new("erreur");
        let good = package(&[1; 1000]);
        // Abîmé, coupé, sans réseau.
        for bytes in [Ok([2; 1000].as_slice()), Ok(&[1; 900]), Err("coupé")] {
            let source = || bytes.map_err(str::to_owned).and_then(source);
            assert!(install_from(&program, &good, source, |_| ()).is_err());
        }
        assert_eq!(fs::read(&program).unwrap(), b"ancienne");
        assert_eq!(temp.names(), ["c.AppImage"]);
    }

    #[test]
    fn only_old_leftovers_are_removed() {
        let (temp, _) = Temp::new("restes");
        let work = temp.0.join(format!("{WORK_PREFIX}1"));
        fs::create_dir(&work).unwrap();
        clean_dir(&temp.0, STALE);
        assert!(work.exists());
        clean_dir(&temp.0, Duration::ZERO);
        assert_eq!(temp.names(), ["c.AppImage"]);
    }

    #[test]
    fn restarting_opens_the_same_documents() {
        let mut command = restart_command(Path::new("/bin/echo"), &["/a b.crac".into()]);
        let output = command.output().unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "/a b.crac\n");
    }
}
