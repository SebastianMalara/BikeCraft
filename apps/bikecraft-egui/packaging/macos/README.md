# Pacchetto macOS

Da un commit pulito, esegui da `apps/bikecraft-egui` su un Mac Apple Silicon
con toolchain Rust arm64, strumenti da riga di comando di Xcode, CMake e
`rsvg-convert` (Homebrew `librsvg`).

```sh
packaging/macos/build-app.sh --dmg
```

In `${CARGO_TARGET_DIR:-target}/macos/` trovi `BikeCraft.app` e
`BikeCraft-<versione>-macos-arm64.dmg`. Il DMG contiene l'app, con firma ad hoc,
e un collegamento ad Applicazioni. Licenze, avvisi e sorgenti per il relink
sono inclusi in `BikeCraft.app/Contents/Resources/`. Vedi [RELINK.md](RELINK.md).

## Prima apertura

Monta il DMG e trascina BikeCraft in Applicazioni. Se Gatekeeper blocca
l'apertura, prova clic destro (o Ctrl-clic) su BikeCraft e scegli **Apri**.
Se il blocco persiste, dopo il tentativo vai in **Impostazioni di Sistema →
Privacy e sicurezza → Apri comunque** e conferma.
[Guida Apple a Gatekeeper](https://support.apple.com/it-it/102445)

Per questa copia ricevuta da una fonte fidata puoi in alternativa rimuovere
l'attributo di quarantena dalla sola app installata.

```sh
xattr -dr com.apple.quarantine "/Applications/BikeCraft.app"
```

## Firma Developer ID e notarizzazione

`package_bundle` in [build-app.sh](build-app.sh) è il punto di integrazione.
Per una futura distribuzione sostituisci la firma ad hoc dell'app con
`codesign --force --sign "$identity" --options runtime --timestamp "$app"`
usando un certificato **Developer ID Application** nel Portachiavi. Per il
DMG, dopo `hdiutil create`, firma l'immagine con la stessa identità e con
`--timestamp`. Invia il DMG firmato con `xcrun notarytool submit` usando
`--keychain-profile` e `--wait`. Dopo l'esito `Accepted`, applica e verifica
il ticket con `xcrun stapler staple` e `xcrun stapler validate` prima di
spostare il DMG nella destinazione finale.
[Guida Apple alla distribuzione macOS](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution)
