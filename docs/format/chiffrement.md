# Documents chiffrés

[Documentation](../README.md) › [Format `.crac`](README.md)

Un document chiffré (`Ctrl+F c`) reste un fichier texte, mais son contenu
n'est plus lisible. Il commence par trois lignes d'en-tête et une ligne
vide :

```
@encrypted 1
kdf argon2id m=65536 t=3 p=1 salt=3q2+7wQFBgcICQoLDA0ODw==
cipher xchacha20poly1305 nonce=AAECAwQFBgcICQoLDA0ODxAREhMUFRYX

Y2hpZmZyw6kgZXQgYXV0aGVudGlmacOp…
…
```

| Ligne | Sens |
|---|---|
| `@encrypted 1` | document chiffré, version 1 du format |
| `kdf argon2id m= t= p= salt=` | dérivation du mot de passe : Argon2id (version 0x13), mémoire en Kio, passes, voies, sel de 16 octets en base64 ; clef de 32 octets |
| `cipher xchacha20poly1305 nonce=` | chiffrement authentifié XChaCha20-Poly1305, nonce de 24 octets en base64, tiré au hasard à chaque enregistrement |

Suit le texte chiffré, étiquette d'authentification (16 octets) comprise,
en **base64** (alphabet standard, `=` de remplissage, lignes de 76
caractères). Les trois lignes d'en-tête, avec leurs fins de ligne, sont
les données associées du chiffrement : modifiées, le document est refusé
comme avec un mauvais mot de passe. Une fois déchiffré, le contenu est un
document `.crac` ordinaire, en UTF-8.

L'application refuse un en-tête qui demanderait plus de 1 Gio de mémoire,
16 passes ou 8 voies. `cracotte::is_encrypted` reconnaît un document
chiffré (première ligne `@encrypted`) ; la bibliothèque ne le déchiffre
pas : elle ne dépend que d'egui.
