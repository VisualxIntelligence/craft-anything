# Usare Claude Code come builder

[English](../claude-code.md) · [Indice italiano](README.md)

Traduzione della guida del progetto alla revisione `eef22259`. Le verifiche e le date riportate
sono quelle della fonte; questa traduzione non dichiara di averle rieseguite.

Craft Anything può usare l'installazione locale di Claude Code dell'utente per le build.
Questa pagina descrive l'integrazione, le ragioni delle sue scelte e ciò che resta da confermare.

## Come funziona

- Craft Anything cerca il programma `claude` sul computer (`PATH` o `~/.local/bin`) e lo esegue
  come processo figlio in modalità headless, usando le opzioni documentate da Anthropic:
  `claude -p <task> --output-format stream-json --verbose`. Per continuare un progetto usa
  `--resume <session>`.
- La directory di lavoro è quella del progetto. I tool di Craft Anything vengono offerti tramite
  `--mcp-config`, con il nostro server MCP `craft-anything-cli mcp --project … --inbox …`, e
  `--strict-mcp-config`. Prima di iniziare, la build verifica che `craft-anything-cli` si avvii;
  se non riesce, lo comunica. Senza il server, Claude Code si ferma alla prima approvazione con
  `MCP tool mcp__craft-anything__core_action_approve … not found. Available MCP tools: none`.
  Il suo log MCP può indicare un eseguibile chiamato `stdio`: è il modo in cui Claude Code
  descrive un comando che non è partito, non un programma presente nella nostra configurazione.
- Il server MCP usa la modalità della build (`--deep` o `--clean-room`). In modalità Deep elenca
  tutti i tool (`--all-tools`).
- In Deep i tool di sola lettura (`Read`, `Glob`, `Grep`) e i nostri tool MCP sono già autorizzati.
  In Clean room lo è soltanto `TodoWrite`: anche le letture passano dal tool di approvazione,
  che rifiuta l'accesso alla cartella o al sito dell'originale, salvo la cartella del progetto.
  Un builder Deep può avviare subagent (`Agent`): ricevono soltanto i tool del builder e i
  permessi della sessione. L'avvio è un'azione della categoria «other tools». Clean room esclude
  `Agent` (#1105).
- Le altre azioni, come scrivere file, eseguire comandi o accedere al web, passano da
  `--permission-prompt-tool mcp__craft-anything__core_action_approve`. Il tool consente le
  modifiche dentro `app/` e una lista fissa di comandi di build (`npm install`, `npm run build`,
  `cargo build`…). Rifiuta i dev server, che non terminano, e classifica il resto: web, comandi,
  file esterni al progetto, push e pubblicazione, eliminazioni esterne, modifiche di sistema,
  altri tool. Ogni progetto può consentire, chiedere o rifiutare per categoria con
  `project_approvals_set`; le categorie senza una scelta seguono Auto mode.
  Quando serve una decisione compare una scheda nell'app: «Allow once / Always for this project /
  Don't allow». «Always» su push, eliminazioni o modifiche di sistema autorizza l'intera categoria
  per quel progetto.
- Il builder può usare `project_approvals_set` soltanto per rendere una categoria più restrittiva,
  anche quando lo chiama tramite `craft-anything-cli` dalla propria shell. Gli agent avviati
  dall'app hanno `CRAFT_ANYTHING_AGENT` impostata. Un comando che nomina `craft.json`, l'inbox,
  il tool di approvazione o quella variabile conta come modifica di sistema. Queste misure alzano
  la soglia, ma non costituiscono una barriera assoluta: un builder autorizzato a eseguire qualsiasi
  comando opera con i permessi dell'utente e potrebbe modificare gli stessi file in altro modo.
  Perciò «commands: allow», valore predefinito di Auto mode, implica fiducia nel builder.
- Nelle build il tool di domande di Claude Code è disabilitato con
  `--disallowedTools AskUserQuestion`. L'agent usa `core_person_ask`, che mostra una scheda con pulsanti.
- Prima della build viene controllato `claude auth status`. Se Claude Code non ha effettuato
  l'accesso, l'esecuzione si interrompe chiedendo di aprire un terminale ed eseguire
  `claude auth login`.

## Chat e domande in Clean room

Fuori da una build non esiste il tool di approvazione. La regola di Clean room, che impedisce
la lettura dell'interno dell'originale, non può quindi dipendere da esso. Non dipende neppure dai
valori predefiniti di Claude Code: questi consentono letture nella propria directory e potrebbero
cambiare con una release o con una nuova regola di autorizzazione (#564).

- Una **chat** Clean room avvia Claude Code con `--disallowedTools` per i tool di file
  (`Read`, `Glob`, `Grep`, `LS`, `NotebookRead`), modifica e web. Un divieto prevale su un permesso:
  Claude opera soltanto attraverso il nostro server, che esclude l'originale (`clean_room.rs`).
  In Deep il comportamento della chat resta quello esistente.
- Una **domanda** su una build Clean room rifiuta gli stessi tool di file, che già non venivano offerti.
- Una chat **ACP** Clean room rifiuta le richieste native di lettura, scrittura, comandi e fetch
  dell'agent, anziché mostrarle come schede autorizzabili con un clic. Le altre richieste,
  come pianificazione e nostri tool, sono consentite.
- Gli altri agent, Codex, Gemini CLI, OpenCode, Antigravity, Hermes e Maki, non sono sottoposti
  a questa restrizione nella chat: conservano l'eventuale sandbox che hanno. Vedi R2.2 nella roadmap.

La fonte non riporta una verifica live di queste restrizioni contro Claude Code o un agent ACP;
sono coperti dai test delle opzioni e del sistema di approvazione.

## Con Flatpak

La build Flatpak può leggere la home, ma non scriverci. Claude Code non può quindi salvare le
conversazioni in `~/.claude`: il primo turno funzionava, mentre `--resume` restituiva
`No conversation found with session ID` (#506). In Flatpak, quando `CLAUDE_CONFIG_DIR` non è
impostata, l'app la fa puntare a `craft-anything/claude` nella propria directory dati scrivibile,
`~/.var/app/ai.storyteller.craft-anything/data/`.

- L'accesso di Claude Code dentro Flatpak è separato da quello sull'host. Il messaggio propone
  il comando da eseguire nella sandbox:
  `flatpak run --command=sh ai.storyteller.craft-anything -c 'CLAUDE_CONFIG_DIR="$XDG_DATA_HOME/craft-anything/claude" "$HOME/.local/bin/claude" auth login'`.
  Craft Anything non legge le credenziali di Claude Code e non le copia.
- Un tuo valore di `CLAUDE_CONFIG_DIR`, per esempio con `flatpak override --user --env=…`, ha
  precedenza. Le build su un altro computer tramite SSH restano invariate.

La fonte non riporta una verifica in un Flatpak reale: i test coprono directory e messaggio.

## Perché il progetto considera questa integrazione conforme ai termini Anthropic

Questa sezione traduce la valutazione della fonte riferita ai termini pubblicati a ottobre 2026.
La pagina *Legal and compliance* di Claude Code stabilisce, secondo la documentazione del progetto:

- I prodotti di terzi non possono offrire il login Claude.ai nelle proprie app, inoltrare richieste
  con le credenziali Free/Pro/Max degli utenti, né raccogliere, conservare o intermediare credenziali
  o token di sessione Claude.ai. L'accesso deve avvenire nel flusso di Anthropic.
- Questo non impedisce all'utente finale di accedere al binario Claude Code non modificato con
  il proprio abbonamento Claude.
- I prodotti che eseguono Claude Code non devono modificare il binario o disabilitarne
  l'autenticazione, né pagare, rivendere o intermediare l'utilizzo di Claude.

Craft Anything esegue il binario `claude` non modificato installato dall'utente. Non legge,
conserva o inoltra credenziali o token, né offre un proprio login Claude: l'accesso avviene in
Claude Code con `claude auth login`. Non paga, rivende o misura a fini di fatturazione l'uso di
Claude: l'addebito riguarda l'utente secondo il suo accordo. Usa opzioni documentate, come modalità
headless, configurazione MCP e tool di approvazione. Descrive l'integrazione con testo normale
(«Builds with Claude Code»), senza usare i loghi Anthropic o il nome Claude Code come nome di
un prodotto o di una funzionalità propria.

## Account e condizioni applicabili

Craft Anything è open source e gira sul computer dell'utente. Chi lo avvia esegue la propria
installazione di Claude Code, collegata al proprio account; l'utilizzo ricade nel suo accordo
con Anthropic, come per qualsiasi script che chiami `claude -p`. La release gratuita è distribuita
su questa base. Le domande seguenti riguardano un'offerta a pagamento, nella quale il progetto
sarebbe parte dell'accordo.

## Questioni aperte prima di un'offerta a pagamento

1. La panoramica dell'Agent SDK richiede un'approvazione per offrire login claude.ai o rate limit
   in prodotti di terzi, inclusi gli agent costruiti con Claude Agent SDK. Craft Anything non
   offre un login, ma orchestra lavoro svolto con l'abbonamento dell'utente. La pagina legale
   consente esplicitamente all'utente di usare il proprio abbonamento con il binario non modificato.
   Resta da **confermare con Anthropic, tramite sales o partnership, l'accettabilità di questa
   orchestrazione su larga scala**, soprattutto per il livello managed previsto.
2. I limiti pubblicizzati per Pro e Max presuppongono un utilizzo individuale ordinario. I cicli
   sono limitati: prima build più fino a sei perfezionamenti nell'app, due nella CLI;
   `--rounds` cambia il limite.
3. Il livello managed, nel quale il progetto paga l'accesso ai modelli, deve usare Claude API
   con una propria chiave e i Commercial Terms, mai gli abbonamenti degli utenti.

## Alternativa prevista

Se il percorso tramite abbonamento diventasse inadatto, lo stesso workflow può usare backend
con chiave API: Settings → AI → Anthropic (Claude API) o OpenRouter. Nello stato descritto dalla
fonte questi backend rispondono alle domande e analizzano target; usarli per le build richiede
un ciclo di tool per scrivere file nell'agent del progetto. Vedi «Next» in [STATUS](../STATUS.md).
