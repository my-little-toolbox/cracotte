---
name: test-visuel
description: Lancer Cracotte sous Xvfb, taper des touches avec xdotool et capturer l'écran pour vérifier un changement visible.
---

# Test visuel sous Xvfb

```bash
cargo build                                  # clippy/test ne refont pas le binaire
S=<scratchpad>; mkdir -p $S/cfg
cp exemples/demo.crac $S/a.crac              # jamais l'original
Xvfb :97 -screen 0 1100x800x24 &>/dev/null &
export DISPLAY=:97 XDG_CONFIG_HOME=$S/cfg    # jamais la config de l'utilisateur
./target/debug/cracotte $S/a.crac &>$S/log &
sleep 3
W=$(xdotool search --name Cracotte | head -1)
xdotool windowfocus $W                       # pas de gestionnaire de fenêtres
xdotool type --delay 40 "texte"
xdotool key ctrl+f q                         # raccourci composé : deux appuis
import -window root $S/capture.png           # puis lire l'image
pkill -x cracotte; pkill -x Xvfb             # jamais pkill -f
```

- Redonner le focus (`windowfocus`) avant chaque série de touches.
- Clic : `xdotool mousemove X Y click 1` (coordonnées de la capture).
- Déplacer, redimensionner, réduire ou agrandir la fenêtre (`window_frame.rs`)
  demande un gestionnaire de fenêtres : `xfwm4 --compositor=off` sous
  `dbus-run-session`, `HOME` isolé.
- Vérifier aussi l'effet sur disque (`head $S/a.crac`) et que le processus
  vit ou s'est arrêté (`pgrep -x cracotte`).
- Thèmes à passer en revue pour un changement de couleur : `cde/classic`,
  `cde/emacs` et `cde/solaris` (`xdotool key ctrl+d t` passe au thème
  suivant, ou `XDG_CONFIG_HOME` avec un `preferences.conf` préparé).
