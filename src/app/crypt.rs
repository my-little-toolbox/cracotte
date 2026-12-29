//! Documents chiffrés par un mot de passe, sans clef à gérer.
//!
//! Le mot de passe est dérivé en clef de 256 bits par **Argon2id**
//! (64 Mio de mémoire, 3 passes : coûteux à essayer en masse, même sur une
//! carte graphique), avec un sel aléatoire de 16 octets propre au fichier.
//! Le document est chiffré et authentifié par **XChaCha20-Poly1305** :
//! un fichier modifié, tronqué ou un mauvais mot de passe sont refusés, sans
//! rien montrer. Le nonce de 24 octets est tiré au hasard à chaque
//! enregistrement : la clef dérivée à l'ouverture sert donc à tous les
//! enregistrements suivants sans redemander le mot de passe ni refaire la
//! dérivation. L'en-tête (paramètres, sel, nonce) est authentifié avec le
//! texte.
//!
//! Le fichier reste du texte (`docs/format/chiffrement.md`) :
//!
//! ```text
//! @encrypted 1
//! kdf argon2id m=65536 t=3 p=1 salt=…
//! cipher xchacha20poly1305 nonce=…
//!
//! …texte chiffré en base64, 76 caractères par ligne…
//! ```

use argon2::{Algorithm, Argon2, Version};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use chacha20poly1305::aead::{Aead, Generate, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::{Zeroize, Zeroizing};

/// Version du format chiffré.
const VERSION: &str = "1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const LINE: usize = 76;

/// Coût d'Argon2id : mémoire en Kio, passes, voies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    pub memory: u32,
    pub passes: u32,
    pub lanes: u32,
}

/// Coût des nouveaux documents chiffrés (deuxième recommandation de la
/// RFC 9106, en une voie : la dérivation n'utilise qu'un cœur).
pub const COST: Cost = Cost {
    memory: 64 * 1024,
    passes: 3,
    lanes: 1,
};

impl Cost {
    /// Un fichier ne peut pas demander plus (1 Gio, 16 passes, 8 voies) :
    /// l'ouvrir ne doit pas bloquer l'application.
    fn is_reasonable(self) -> bool {
        (1..=8).contains(&self.lanes)
            && (1..=16).contains(&self.passes)
            && (8 * self.lanes..=1024 * 1024).contains(&self.memory)
    }
}

/// Clef d'un document ouvert, effacée de la mémoire quand on la lâche.
#[derive(Clone)]
pub struct Key {
    key: Zeroizing<[u8; 32]>,
    salt: [u8; SALT_LEN],
    cost: Cost,
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

/// Ce qui empêche d'ouvrir un document chiffré.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Mot de passe faux, ou fichier modifié depuis son chiffrement.
    WrongPassword,
    /// Fichier illisible : en-tête, base64, paramètres.
    Format(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::WrongPassword => f.write_str("mot de passe incorrect (ou fichier altéré)"),
            Error::Format(why) => write!(f, "document chiffré illisible : {why}"),
        }
    }
}

impl Key {
    /// Nouvelle clef (sel tiré au hasard) pour chiffrer un document.
    pub fn new(password: &str) -> Self {
        Self::derive(password, Generate::generate(), COST).expect("coût par défaut valide")
    }

    fn derive(password: &str, salt: [u8; SALT_LEN], cost: Cost) -> Result<Self, Error> {
        let params = argon2::Params::new(cost.memory, cost.passes, cost.lanes, Some(32))
            .map_err(|e| Error::Format(e.to_string()))?;
        let mut key = Zeroizing::new([0; 32]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(password.as_bytes(), &salt, key.as_mut())
            .map_err(|e| Error::Format(e.to_string()))?;
        Ok(Self { key, salt, cost })
    }

    /// Texte du fichier : `plain` chiffré, nonce neuf.
    pub fn seal(&self, plain: &str) -> String {
        let nonce = XNonce::generate();
        let header = header(self.cost, &self.salt, &nonce);
        let cipher = XChaCha20Poly1305::new((&*self.key).into());
        let sealed = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plain.as_bytes(),
                    aad: header.as_bytes(),
                },
            )
            .expect("chiffrement en mémoire");
        let body = BASE64.encode(sealed);
        let mut text = header;
        text.push('\n');
        for chunk in body.as_bytes().chunks(LINE) {
            // Base64 : que de l'ASCII.
            text.push_str(std::str::from_utf8(chunk).unwrap_or_default());
            text.push('\n');
        }
        text
    }
}

/// Ouvre le texte d'un document chiffré : son contenu en clair, et la clef
/// qui servira à le réenregistrer.
pub fn open(password: &str, text: &str) -> Result<(Zeroizing<String>, Key), Error> {
    let bad = |why: &str| Error::Format(why.to_owned());
    let mut lines = text.lines();
    let mut next = || lines.next().map(str::trim_end).unwrap_or_default();
    let (first, kdf, cipher) = (next(), next(), next());
    match first.split_whitespace().collect::<Vec<_>>()[..] {
        [cracotte::ENCRYPTED, VERSION] => {}
        [cracotte::ENCRYPTED, _] => return Err(bad("version inconnue")),
        _ => return Err(bad("en-tête absent")),
    }
    let kdf = fields(kdf, "kdf", "argon2id").ok_or_else(|| bad("ligne kdf"))?;
    let number = |name: &str| -> Result<u32, Error> {
        kdf.get(name)
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| bad(&format!("paramètre {name}")))
    };
    let cost = Cost {
        memory: number("m")?,
        passes: number("t")?,
        lanes: number("p")?,
    };
    if !cost.is_reasonable() {
        return Err(bad("paramètres d'Argon2 hors limites"));
    }
    let salt: [u8; SALT_LEN] = decode(kdf.get("salt"))
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| bad("sel"))?;
    let cipher =
        fields(cipher, "cipher", "xchacha20poly1305").ok_or_else(|| bad("ligne cipher"))?;
    let nonce: XNonce = decode(cipher.get("nonce"))
        .and_then(|s| <[u8; NONCE_LEN]>::try_from(s).ok())
        .ok_or_else(|| bad("nonce"))?
        .into();
    if !next().is_empty() {
        return Err(bad("ligne vide attendue après l'en-tête"));
    }
    let body: String = lines.map(str::trim).collect();
    let sealed = BASE64.decode(body).map_err(|_| bad("base64"))?;

    let key = Key::derive(password, salt, cost)?;
    let header = header(cost, &salt, &nonce);
    let plain = XChaCha20Poly1305::new((&*key.key).into())
        .decrypt(
            &nonce,
            Payload {
                msg: &sealed,
                aad: header.as_bytes(),
            },
        )
        .map_err(|_| Error::WrongPassword)?;
    let plain = String::from_utf8(plain).map_err(|e| {
        e.into_bytes().zeroize();
        bad("contenu qui n'est pas du texte")
    })?;
    Ok((Zeroizing::new(plain), key))
}

/// Les trois lignes d'en-tête, authentifiées avec le contenu.
fn header(cost: Cost, salt: &[u8], nonce: &XNonce) -> String {
    format!(
        "{} {VERSION}\nkdf argon2id m={} t={} p={} salt={}\ncipher xchacha20poly1305 nonce={}\n",
        cracotte::ENCRYPTED,
        cost.memory,
        cost.passes,
        cost.lanes,
        BASE64.encode(salt),
        BASE64.encode(nonce),
    )
}

/// `kdf argon2id m=… t=…` : les champs `nom=valeur`, si la ligne commence
/// par `word` puis `algorithm`.
fn fields<'a>(
    line: &'a str,
    word: &str,
    algorithm: &str,
) -> Option<std::collections::HashMap<&'a str, &'a str>> {
    let mut words = line.split_whitespace();
    (words.next() == Some(word) && words.next() == Some(algorithm)).then_some(())?;
    words.map(|w| w.split_once('=')).collect()
}

fn decode(value: Option<&&str>) -> Option<Vec<u8>> {
    BASE64.decode(value?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Coût réduit : les tests restent rapides.
    const CHEAP: Cost = Cost {
        memory: 64,
        passes: 1,
        lanes: 1,
    };

    fn key(password: &str) -> Key {
        Key::derive(password, [7; SALT_LEN], CHEAP).unwrap()
    }

    #[test]
    fn sealing_then_opening_gives_the_same_text() {
        let plain = "* Secret\nJournal intime, été 2026.\n".repeat(20);
        let text = key("correct horse").seal(&plain);
        assert!(cracotte::is_encrypted(&text));
        assert!(!text.contains("Secret"));
        assert!(text.lines().all(|l| l.len() <= LINE));
        let (opened, again) = open("correct horse", &text).unwrap();
        assert_eq!(opened.as_str(), plain);
        // La clef rendue resserre sans redemander le mot de passe.
        let (twice, _) = open("correct horse", &again.seal("autre\n")).unwrap();
        assert_eq!(twice.as_str(), "autre\n");
    }

    /// Écrit par la version 0.1.0 (argon2 0.5, chacha20poly1305 0.10) : une
    /// mise à jour de ces crates ne doit jamais empêcher de l'ouvrir.
    #[test]
    fn a_document_from_the_first_version_still_opens() {
        let text = "\
@encrypted 1
kdf argon2id m=65536 t=3 p=1 salt=AmYLq9xOIO5QPsoJzZTJBw==
cipher xchacha20poly1305 nonce=ecf+MP2tX34r8b1bXPLeDYnPbTkY7Daz

ygzbGYeU4XRZJa8HucJKEvrIWPqGZmmj3ENht76/yaA/RYC8CPEKTQ==
";
        let (plain, key) = open("mot de passe é", text).unwrap();
        assert_eq!(plain.as_str(), "* Secret\nécrit par old\n");
        assert_eq!(key.cost, COST);
    }

    /// L'effacement est une option de la crate : sans elle, ceci ne compile
    /// pas.
    #[test]
    fn the_cipher_erases_its_key() {
        fn erased<T: zeroize::ZeroizeOnDrop>() {}
        erased::<XChaCha20Poly1305>();
    }

    #[test]
    fn each_save_draws_a_new_nonce() {
        let k = key("pw");
        assert_ne!(k.seal("même"), k.seal("même"));
    }

    #[test]
    fn a_wrong_password_or_an_altered_file_is_refused() {
        let text = key("bon").seal("contenu\n");
        assert_eq!(open("mauvais", &text).unwrap_err(), Error::WrongPassword);
        // Paramètres modifiés dans l'en-tête : authentifiés, donc refusés.
        let altered = text.replace("t=1", "t=2");
        assert_eq!(open("bon", &altered).unwrap_err(), Error::WrongPassword);
        // Un caractère du contenu changé.
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let last = lines.last_mut().unwrap();
        let c = if last.starts_with('A') { "B" } else { "A" };
        last.replace_range(0..1, c);
        let altered = lines.join("\n");
        assert_eq!(open("bon", &altered).unwrap_err(), Error::WrongPassword);
    }

    #[test]
    fn a_malformed_or_greedy_header_is_refused_before_deriving() {
        let text = key("pw").seal("x");
        assert!(matches!(
            open("pw", "* Pas chiffré\n"),
            Err(Error::Format(_))
        ));
        assert!(matches!(
            open("pw", &text.replace("@encrypted 1", "@encrypted 9")),
            Err(Error::Format(_))
        ));
        // Un fichier qui demanderait 4 Gio de mémoire n'est pas ouvert.
        assert!(matches!(
            open("pw", &text.replace("m=64", "m=4194304")),
            Err(Error::Format(_))
        ));
    }

    #[test]
    fn the_default_cost_is_accepted() {
        assert!(COST.is_reasonable());
        const { assert!(COST.memory >= 64 * 1024 && COST.passes >= 3) };
    }

    /// Un fichier coupé ou abîmé n'importe où est refusé, sans arrêt.
    #[test]
    fn a_damaged_file_is_always_refused() {
        let text = key("pw").seal("contenu secret, assez long pour faire plusieurs lignes\n");
        for cut in 0..text.trim_end().len() {
            assert!(open("pw", &text[..cut]).is_err(), "coupé à {cut}");
        }
        for (from, to, why) in [
            ("kdf argon2id", "kdf scrypt", "ligne kdf"),
            (" t=1", "", "paramètre t"),
            ("p=1", "p=x", "paramètre p"),
            ("t=1", "t=0", "hors limites"),
            ("salt=", "salt=%", "sel"),
            ("cipher x", "cipher y", "ligne cipher"),
            ("nonce=", "nonce=A", "nonce"),
            ("\n\n", "\nintrus\n", "ligne vide"),
            ("\n\n", "\n\n%", "base64"),
        ] {
            let error = open("pw", &text.replacen(from, to, 1)).unwrap_err();
            assert!(error.to_string().contains(why), "{from:?} : {error}");
        }
        assert!(Error::WrongPassword.to_string().contains("incorrect"));
    }

    /// Ni la clef ni le mot de passe ne sortent dans un message de débogage.
    #[test]
    fn the_key_is_never_printed() {
        assert_eq!(format!("{:?}", key("pw")), "Key(…)");
    }
}
