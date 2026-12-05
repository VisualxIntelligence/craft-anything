# Pubblicare una release

[Indice italiano](README.md) · [Originale inglese](../releasing.md)

Traduzione assistita da AI della fonte alla revisione `eef22259`; revisione madrelingua pendente.
Le verifiche e le regole descritte sono quelle della fonte, non nuove prove eseguite per questa traduzione.
La nota sulla CI è corretta insieme alla fonte inglese in seguito alla review di questa PR.

La release corrisponde al contenuto del branch `release`. Un push avvia
`.github/workflows/release.yml`, che compila, firma e impacchetta tutte le piattaforme e allega
i file a una GitHub Release in bozza. Un maintainer la pubblica quando tutti i job sono verdi.
La firma richiede i certificati dei maintainer, nei segreti dell'ambiente `release`, accessibili
solo dal branch omonimo; le esecuzioni nei fork producono quindi pacchetti non firmati.

`ci.yml` controlla ogni PR e push su `main` tramite il workflow gate condiviso, senza
condizione sulla visibilità del repository: anche i repository privati possono consumare
minuti Actions. Si può avviare manualmente con `gh workflow run ci.yml --ref main`.
Gli altri workflow (`freebsd.yml`, `windows-arm64.yml`, `packaging-lint.yml`)
si avviano con `gh workflow run <file>`.

## Preparare una release

1. Incrementa la versione su `main` con `cargo xtask version set X.Y.Z`. La versione workspace
   nel `Cargo.toml` radice è l'unica fonte; `cargo xtask version` la stampa.
2. Porta `release` a `main` con un fast-forward. Il push esegue `.github/workflows/release.yml`
   e crea o aggiorna la bozza **Craft Anything vX.Y.Z** per tutte le piattaforme.
3. Quando tutti i job sono verdi, verifica la build Deep dai pacchetti su macOS e Windows,
   come descritto sotto. Pubblica la bozza solo dopo entrambi gli esiti positivi.
4. Dopo la pubblicazione, segui la checklist dei ticket.

Per una prova delle piattaforme non firmate da qualsiasi branch:
`gh workflow run release.yml --ref <branch>`.

## Prima della pubblicazione: una build Deep dai pacchetti

Esegui il controllo su Mac e Windows usando i pacchetti finali allegati alla bozza.
Avviare solo la CLI inclusa verifica che parta (#91); una vera build Claude Code controlla anche
che Claude Code accetti i tool MCP (#490). Una build dai sorgenti o una CLI trovata nel PATH
non verificano il contenuto del pacchetto.

1. Installa o estrai il pacchetto candidato e apri l'app desktop. Su macOS usa `Craft Anything.app`
   dal DMG; su Windows indica se usi l'MSI o lo zip portable estratto. Controlla `--version`
   della CLI inclusa tramite percorso completo: accanto all'eseguibile Windows oppure
   `Craft Anything.app/Contents/MacOS/craft-anything-cli` su macOS. La versione deve coincidere
   con quella candidata. Mantieni app e CLI insieme per tutta la verifica.
2. Usa come builder una versione locale di Claude Code con accesso già effettuato. Registra
   versione di Claude Code e sistema operativo. In Craft Anything seleziona Deep e crea un
   progetto nuovo da una piccola app di tua proprietà, chiedendo un risultato concreto che
   puoi compilare e avviare. Disattiva Auto mode per verificare le richieste di autorizzazione.
3. Chiedi al builder di chiamare `core_session_show` e comunicare la modalità prima della build.
   Il risultato deve indicare Deep. Verifica inoltre che il server Craft MCP sia la CLI
   inclusa nel pacchetto del punto 1, usando se serve il log MCP di Claude Code.
   Un server proveniente da un'altra installazione non supera il controllo.
4. Chiedi una scrittura o un comando che raggiunga `core_action_approve` e mostri una card di
   approvazione in Craft Anything. Rispondi **Allow once** sulla card e verifica che il builder
   continui con l'azione autorizzata. Serve una card effettivamente mostrata e gestita:
   approvazioni automatiche per normali modifiche all'app o comandi di build noti non valgono.
   Le regole sono nella [guida Claude Code](claude-code.md).
5. Lascia terminare build e controlli, usa Play e verifica il comportamento richiesto. Il test
   passa solo se la chiamata Craft riesce, la card appare ed è gestita con **Allow once**,
   il builder prosegue, la sessione arriva a Ready e il risultato si avvia e fa quanto chiesto.
   Tool mancanti, server che non parte, approvazione assente o bloccata e check falliti devono
   essere risolti; ripeti poi la verifica prima di pubblicare.

Registra per piattaforma: nome del pacchetto, versione e commit candidati, versioni di OS e
Claude Code, richiesta, risultato del tool, card e risposta, prosecuzione del builder, esito di
build/check e Play, nella PR di release o nelle note di validazione. Escludi credenziali e
percorsi personali. Una piattaforma non verificata resta pendente e la release rimane in bozza.

## Dopo la pubblicazione: chiudere i ticket in attesa della release

Un fix su `main` non aiuta chi usa una release precedente. Chiudi i ticket in attesa solo dopo
la pubblicazione della versione che contiene il fix.

1. Trova tutti i ticket aperti segnalati come risolti ma in attesa di release. Controlla issue,
   follow-up della roadmap e fix introdotti dall'ultima release; non affidarti alla sola label `fixed`.
2. Verifica per ciascuno che il fix sia nella versione pubblicata, confrontando commit e tag con
   `git merge-base --is-ancestor <fix-commit> <release-tag>`, non con il `main` odierno.
   Leggi versione e sintomi del ticket. Lascialo aperto se la causa è incerta, il fix manca
   dalla release oppure resta lavoro correlato.
3. Chiudi i ticket coperti con un commento che nomina la versione pubblicata, collega release
   e fix e invita a segnalare nuovamente se il problema persiste dopo l'aggiornamento.
   Specifica se il caso è stato riprodotto o verificato diversamente; non dichiarare prove mai eseguite.
4. Aggiorna i follow-up di release nella roadmap, mantenendo una riga non spuntata per il lavoro
   ancora in attesa. Registra sintomi irrisolti e verifiche mancanti nell'elemento corrispondente.

## Contenuto dei pacchetti

| Piattaforma | File |
|---|---|
| macOS | `craft-anything-<v>-macos-universal.dmg` (`Craft Anything.app`), `craft-anything-cli-<v>-macos-universal.zip` |
| Windows | `craft-anything-<v>-windows-{x64,x86,arm64}.msi` e `-portable.zip` |
| Linux | `craft-anything-<v>-linux-{x86_64,aarch64}.{AppImage,AppImage.zsync,deb,rpm,tar.gz,flatpak}`, `craft-anything-<v>-linux-riscv64.tar.gz` |
| FreeBSD | `craft-anything-<v>-freebsd-x86_64.tar.gz` |
| Web | `craft-anything-web-<v>.zip` (browser viewer, `apps/craft-anything-web`) |

È incluso anche `SHA256SUMS.txt`.

## Scelte specifiche dell'app

- **Nessuna associazione ai file.** Craft Anything apre qualsiasi file, quindi non rivendica
  tipi di file o schemi URL. Appare in «Apri con» su Windows e accetta percorsi dalla CLI.
  I progetti `*.cany` sono cartelle.
- **Eseguibile macOS:** `Craft Anything.app/Contents/MacOS/craft-anything`. Solo il bundle ha il
  nome visualizzato. `craft-anything-cli` è accanto all'app, come nello zip Windows: l'app lo
  avvia come server MCP per i coding agent; senza di esso non può eseguire build (#91).
- **Windows portable:** lo zip include `portable.txt`. Finché è accanto all'exe, le impostazioni
  sono in `CraftAnythingData\` (`crates/engine/src/settings.rs`).
- **Flatpak:** concede `--share=network` per backend AI e download degli engine,
  `--filesystem=home:ro` per i file da ispezionare tramite percorso e
  `--filesystem=xdg-documents/Craft Anything:create` per creare e scrivere la cartella
  predefinita dei progetti (#505).
- **Font:** quelli in `assets/fonts` sono OFL-1.1. Release e CI incorporano anche craft-fonts
  al commit fissato in `release.yml` e `ci.yml`, con `CRAFT_FONTS_DIR` e `CRAFT_FONTS_REQUIRED=1`:
  fornisce fallback per coreano, cinese, giapponese, thai, arabo, ebraico, devanagari e simboli.
  Senza di essi compaiono riquadri (#19). Se `CRAFT_FONTS_REQUIRED=1`, la build fallisce quando
  `CRAFT_FONTS_DIR` manca o non è valido: imposta entrambi. Ogni pacchetto include le licenze
  `OFL-*.txt`; quelle craft-fonts sono chiamate `OFL-<font>.txt`.
- **WiX UpgradeCode:** `8F69A8B5-4384-479B-B3FF-93C5374BCA51` appartiene permanentemente a Craft Anything.
