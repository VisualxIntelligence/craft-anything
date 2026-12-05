# Usare Codex con Craft Anything

[English](../codex.md) · [Indice italiano](README.md)

Traduzione della guida alla revisione `eef22259`. Le verifiche storiche riportate appartengono
alla fonte e non sono nuove verifiche eseguite durante la traduzione.
Il comando di verifica manuale è corretto insieme alla fonte inglese in seguito alla review di questa PR.

Craft Anything raggiunge Codex in due modi; entrambi devono rispettare l'approvazione dei tool
prevista da Codex.

## Trovare e controllare Codex su macOS

Un'app aperta dal Dock non eredita il `PATH` del terminale. Se non trova Codex nel `PATH`, il
rilevamento e l'esecuzione cercano la CLI anche nei percorsi noti di ChatGPT.app e Codex.app,
prima in Applications dell'utente e poi in Applications di sistema. Sono accettati soltanto file
eseguibili: il programma grafico desktop non viene usato come coding agent. Un programma scelto
esplicitamente e il `PATH` hanno precedenza sui bundle. Anche il comando salvato come semplice
`codex` usa questo fallback. Non vengono modificati i profili della shell, creati symlink globali,
eseguite scansioni ricorsive o avviate app.

In Settings → AI aggiungi Codex da Found on this computer → Coding agents, quindi usa **Check**
nella sua riga. Il controllo esegue `--version` e `login status` del programma selezionato su un
worker. `craft-anything-cli ai test <name>` usa la stessa API headless. Non invia prompt e mantiene
`version_only` a true: installazione e accesso non dimostrano disponibilità dei modelli o utilizzo
residuo. Un risultato di stato sconosciuto o non riuscito lascia invariata la risposta della
versione, senza dichiarare l'accesso riuscito. Ogni agent CLI locale configurato ha la stessa
azione Check; l'adapter decide se può verificare l'accesso, usando, quando supportata, la directory
di configurazione scelta per quel backend.

L'autenticazione appartiene a Codex. Avvia il programma Codex selezionato con `login` in un
terminale e scegli Sign in with ChatGPT, oppure usa l'accesso tramite chiave API supportato da
Codex. Craft Anything non legge, copia o conserva file di credenziali o token di Codex. Non si
tratta di OAuth ChatGPT nativo dentro Craft Anything e non cambia sandbox, approvazioni o modello
di Codex. Uno stato noto di mancato accesso e gli errori di autenticazione riconosciuti includono
istruzioni per accedere. Errori diversi, come una login shell non riuscita, non ricevono consigli
di autenticazione. I test di connessione SSH conservano il comportamento esistente: Check in
Settings riguarda soltanto il computer locale.

I test isolati coprono percorsi dei bundle, eseguibilità, ordine delle directory, interpretazione
dello stato di login, controllo della CLI scelta e risultato in Settings. Le fixture usano
programmi fittizi e directory temporanee, mai credenziali reali. Questi test non dimostrano il
funzionamento con account reali su Windows/Linux o la disponibilità dei modelli.

## Perché un tool può essere rifiutato

`codex exec` non è interattivo: non ha una persona a cui chiedere e usa la policy `never`.
Un tool che il server MCP non dichiara di sola lettura, come `rebuild_start`, viene rifiutato
prima che il nostro server riceva la chiamata, con
`requires approval, but approval policy is never`. È una decisione delle impostazioni di Codex;
il consenso di Craft Anything è un controllo distinto e successivo.

## Impostazioni applicate

Sul lato Codex sono già approvati soltanto i tool che Craft Anything limita direttamente
(`AGENT_APP_PREAPPROVED_TOOLS` nell'engine): `rebuild_start`, che chiede prima di eseguire un coding
agent, e `assets_image_generate` e `assets_model_generate`, attivi soltanto quando hai abilitato
asset generati per il progetto. Questi rispettano il budget e chiedono prima di superarlo (#1464).
Gli altri tool conservano la policy che hai impostato in Codex. Se lo avevi configurato prima di
questa modifica, esegui di nuovo `craft-anything-cli setup --client codex --yes` per aggiungere i
tool degli asset.

Se il feed della build segnala il blocco di un altro tool, per esempio `build_command_run`,
ripetere setup non lo cambia (#1867). Per consentirlo durante una build, approvalo nel
`config.toml` di Codex: setup conserva questa scelta. Setup scrive `tools` come tabella inline;
aggiungi quindi il tool al suo interno:

```toml
tools = { rebuild_start = { approval_mode = "approve" }, build_command_run = { approval_mode = "approve" } }
```

Non puoi aggiungere `[mcp_servers.craft-anything.tools.build_command_run]` dopo una tabella inline
`tools`: TOML restituisce `cannot extend value of type inline table with a dotted key`.
Se usi già `[mcp_servers.craft-anything.tools]`, aggiungi invece
`build_command_run = { approval_mode = "approve" }` in quella tabella.

- **Collegare Codex a Craft Anything**, con `craft-anything-cli setup --client codex --yes` o
  dalla schermata Connect, scrive la voce in `~/.codex/config.toml`, oppure in
  `$CODEX_HOME/config.toml` se la variabile è impostata:

  ```toml
  [mcp_servers.craft-anything]
  command = "…/craft-anything-cli"
  args = ["mcp"]
  startup_timeout_sec = 30
  tools = { rebuild_start = { approval_mode = "approve" } }
  ```

  Le altre voci e i commenti restano invariati. Il file precedente è conservato come
  `config.toml.craft-anything.backup`. Le impostazioni aggiunte alla nostra voce, come `env`,
  `enabled_tools` e approvazioni di altri tool, vengono conservate negli aggiornamenti.
  Il prossimo setup sovrascrive invece un tuo `approval_mode` per `rebuild_start`.
  `craft-anything-cli doctor --client codex` segnala una voce senza quell'approvazione come
  «a different copy or shape of the command»; ripetere setup la corregge.
- **Una build Codex avviata dall'app** passa le stesse impostazioni a `codex exec` tramite `-c`:
  non serve modificare la configurazione. Chat e build avviano il server MCP con `--all-tools`,
  perché Codex non aggiorna la lista dei tool chiamabili dopo `enable_toolset`. Tutti i tool
  consentiti nella modalità corrente sono quindi elencati dall'inizio; i limiti Clean room restano.

## Chi continua a chiedere il consenso

Approvare `rebuild_start` in Codex non elimina il consenso di Craft Anything: il server chiede
prima di eseguire un coding agent. Chi può rispondere dipende da come è stato avviato il server.

- **Le build avviate dall'app** usano l'inbox del progetto: rispondi nell'app con Allow / Don't allow.
- **La voce creata da setup** avvia `craft-anything-cli mcp` da solo, senza un'app collegata:
  non compare una scheda e la chiamata restituisce `consent_required`, senza eseguire nulla.
  Per permettere a Codex di avviare build così, aggiungi `"--allow-run"` agli `args`: ogni tool
  che esegue codice viene allora considerato autorizzato, quindi fallo soltanto per un Codex di
  cui ti fidi. In alternativa avvia la build dall'app.

In Clean room i tool che accedono all'originale restano rifiutati in entrambi i casi.

## Se il problema continua

Il rifiuto di un nostro tool descrive cosa è stato bloccato e come correggerlo, anziché mostrare
`null`. Un rifiuto di un altro server MCP conserva il testo di Codex, perché il nostro setup non
può cambiare la policy di quel server. Per approvare altri tool, aggiungi
`<tool> = { approval_mode = "approve" }` alla tabella `tools` di `config.toml`, nella forma inline
scritta da setup, e riavvia la chat. Non approviamo tutti i tool con
`default_tools_approval_mode = "approve"`: includerebbe tool senza un controllo proprio, come
`project_inbox_answer`, che può rispondere a un'approvazione pendente.

La fonte riporta una verifica del rilevamento iniziale con Codex CLI 0.166.0, modello su loopback
e server MCP reale: Codex riceveva 107 tool consentiti in Clean room, inclusi tool non Core,
mentre quelli riservati a Deep restavano nascosti. Non era una build con account reale.

## Continuare una sessione Codex

L'adapter salva il thread id comunicato da Codex e usa `codex exec resume <id>` nei turni
successivi, anche riaprendo un progetto con sessione salvata. Ripassa modello, sandbox e
configurazione MCP. Le opzioni riservate a exec precedono `resume`; l'id è protetto come dato
posizionale e il prompt continua ad arrivare su stdin. Non seleziona mai l'ultima sessione
non collegata al progetto.

I test degli argomenti e un programma locale sostitutivo coprono primo turno, secondo turno e
riapertura. Per controllare esplicitamente un Codex installato con un account reale, compila la
CLI ed esegui l'esempio manuale:

```sh
cargo build -p craft-anything-cli
PATH="$PWD/target/debug:$PATH" cargo run -p craft-anything-ai --example codex_resume_smoke
```

Il modello è facoltativo: per sceglierlo, aggiungi `-- model-name` al comando. L'esempio usa l'accesso e la disponibilità del modello di Codex e non
fa parte dei test automatici. Per questa verifica ignora la configurazione utente, chiama il tool
reale `core_targets_list`, crea un file in un workspace temporaneo con sandbox workspace-write,
e controlla che un turno successivo in memoria e una conversazione riaperta mantengano thread e
marker. Il workspace temporaneo viene eliminato; Codex conserva la sua normale registrazione della
sessione. Non verifica un intero progetto Study → Build → Check → Ready o il comportamento grafico.

La fonte riporta un esito positivo su macOS con Codex CLI 0.169.0-alpha.11.1, `gpt-6.1-sol` e
accesso ChatGPT esistente il 14 novembre 2026.

L'ordine degli argomenti di resume, incluso `--sandbox` prima di `resume`, è stato verificato
live soltanto su quella versione. Le release precedenti, inclusa 0.167, non sono state verificate
con questo adapter; la CLI controllata non supporta `--sandbox` dopo `resume`.
La PR sovrapposta #1805 descrive una soluzione con override di configurazione su 0.167.

Un thread salvato mancante è segnalato su stderr come `no rollout found for thread id`.
L'adapter contrassegna la sessione come mancante, cancella l'id salvato e spiega che una nuova
domanda inizierà una nuova conversazione. Altri errori stderr non cancellano la sessione.
Per includere questo recupero nella verifica live, aggiungi `--missing-thread` dopo il modello:
prova prima un id deliberatamente inesistente e poi i normali controlli di primo turno, seguito
e riapertura. La fonte riporta un esito positivo su macOS con 0.169.0-alpha.11.1 il 14 novembre 2026.

L'adapter nativo rifiuta `--worktree` prima di ogni turno, perché Codex 0.169 lo rifiuta con resume.
Scegli invece la directory di un worktree esistente come cartella del progetto.
Rifiuta anche `--ephemeral`, perché Codex non conserva quelle conversazioni e i loro id non sono
riutilizzabili. Rimuovi l'opzione per usare la conversazione salvata del progetto. Una regressione
con subprocess verifica che entrambi i tentativi spieghino il rifiuto, non avviino Codex e non
salvino un id di sessione.
