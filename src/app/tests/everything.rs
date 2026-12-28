//! Aucune commande ne plante, où que soit le curseur, dans aucun thème.

use super::*;

/// Un bloc de chaque sorte, avec ce qu'il peut porter.
const ALL_KINDS: &str = "@title Tout\n@site.lang fr\n\n* TODO [#A] Un titre [%] :a:b:\nDEADLINE: <2026-12-09 Wed +1w> SCHEDULED: <2026-12-08 Tue>\nTexte avec *du gras* et [un lien](doc://index), <2026-12-10 Thu>.\n@note x\n\n- [ ] une case\n  - [x] dessous\n- puce\n1. un\n2. deux\n— Dialogue\n\n> Cité\n\n> [info]\n> Bon à savoir\n\n@code rust\nfn main() {}\n@end code\n\n| a | b |\n|---+---|\n| 1 | 2 |\n@formula $2=$1*2\n\n@image.file absente.png\n@image.size 30x20\n\n** DONE Dessous\nFin\n";

/// Toutes les commandes des menus, curseur dans chaque sorte de bloc ; ce
/// qui reste se relit toujours, et Échap ramène au document.
#[test]
fn every_shortcut_works_everywhere() {
    let blocks = cracotte::parse(ALL_KINDS).blocks.len();
    std::thread::scope(|scope| {
        for bindings in keymap::BINDINGS.chunks(keymap::BINDINGS.len().div_ceil(8)) {
            scope.spawn(move || {
                let mut bench = Bench::empty();
                for binding in bindings {
                    let chord = format!("{} {}", binding.prefix, binding.key);
                    for index in 0..blocks {
                        // Un document neuf à chaque fois.
                        bench.app.buffers.clear();
                        let doc = cracotte::parse(ALL_KINDS);
                        bench.app.add_buffer(None, doc, None);
                        let buffer = bench.app.buffer_mut();
                        let block = &buffer.doc.blocks[index];
                        if !block.kind.is_selectable() {
                            continue;
                        }
                        let at = block.text.chars().count().min(2);
                        let block = block.id;
                        buffer.editor.focus(cracotte::ops::Caret { block, at });
                        bench.frame(Vec::new());
                        bench.chord(&chord);
                        assert!(bench.reads_back(), "{chord} sur le bloc {index}");
                        bench.key(Key::Escape);
                        bench.key(Key::Escape);
                        assert!(bench.app.prompt.is_none(), "{chord} : saisie restée");
                        assert!(bench.app.pane.is_none(), "{chord} : buffer resté");
                        bench.app.allow_close = false;
                    }
                }
            });
        }
    });
}

#[test]
fn every_theme_draws_every_block() {
    let mut bench = Bench::with(ALL_KINDS);
    for _ in Theme::ALL {
        for text in ["Un titre", "une case", "Cité", "Bon à savoir", "fn main"] {
            bench.sees(text);
        }
        let before = bench.app.settings.theme;
        bench.chord("d t");
        assert_ne!(bench.app.settings.theme, before);
        // Le choix est gardé d'un lancement à l'autre.
        let saved = bench.file("config/preferences.conf");
        assert!(saved.contains(bench.app.settings.theme.id()), "{saved}");
    }
    bench.is(ALL_KINDS);
    assert!(!bench.dirty());
}

/// Des touches au hasard, comme un chat sur le clavier : rien ne plante,
/// et le document reste lisible.
#[test]
fn random_keys_never_break_anything() {
    std::thread::scope(|scope| {
        for seed in 0..8 {
            scope.spawn(move || random_keys(seed));
        }
    });
}

fn random_keys(seed: u64) {
    let mut state = (seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut below = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 16) as usize % n
    };
    let mut bench = Bench::with(ALL_KINDS);
    const KEYS: [Key; 14] = [
        Key::Enter,
        Key::Enter,
        Key::Backspace,
        Key::Backspace,
        Key::Delete,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::Tab,
        Key::Escape,
        Key::Home,
        Key::End,
        Key::PageDown,
    ];
    const SHIFTS: [Modifiers; 5] = [
        Modifiers::NONE,
        Modifiers::NONE,
        Modifiers::NONE,
        Modifiers::SHIFT,
        Modifiers::COMMAND,
    ];
    let mut done = Vec::new();
    for _ in 0..400 {
        match below(10) {
            0..=2 => {
                let c = ["a", "é", " ", "*", "|", "-", "@", "🦄"][below(8)];
                done.push(format!("« {c} »"));
                bench.write(c);
            }
            3..=7 => {
                let (key, modifiers) = (KEYS[below(KEYS.len())], SHIFTS[below(SHIFTS.len())]);
                done.push(format!("{modifiers:?} {key:?}"));
                bench.key_with(key, modifiers);
            }
            _ => {
                let binding = &keymap::BINDINGS[below(keymap::BINDINGS.len())];
                // Quitter arrêterait l'essai.
                if binding.command == Command::Quit {
                    continue;
                }
                let chord = format!("{} {}", binding.prefix, binding.key);
                done.push(chord.clone());
                bench.chord(&chord);
            }
        }
        let last = &done[done.len().saturating_sub(12)..];
        assert!(bench.reads_back(), "graine {seed}, à la fin de {last:#?}");
    }
}
