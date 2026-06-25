# f-ls-windows

Petit binaire Rust Windows-only pour déclencher une séquence d'inputs via 16 raccourcis globaux.

Par défaut, les raccourcis sont :

- `Shift+1` à `Shift+0`
- `F1` à `F6`

Chaque raccourci envoie, via `user32.dll` :

1. `Flèche gauche`
2. un déplacement souris relatif
3. un clic gauche

Les déplacements souris existent dans la configuration, mais ils sont à `0, 0` par défaut. Renseigne-les dans `src/config.rs` quand tu connais les deltas exacts.

## Build

```bash
cargo build --release
```

Le programme ne fonctionne que sous Windows. Sur une autre plateforme, il compile et affiche une erreur proprement au lancement.

## Notes techniques

- Hotkeys globaux avec `RegisterHotKey`.
- Boucle de messages avec `GetMessageW`.
- Injection groupée avec `SendInput`, pour limiter la latence et garder l'ordre exact.
- `MOD_NOREPEAT` est ajouté à l'enregistrement pour éviter les répétitions quand une touche reste enfoncée.
