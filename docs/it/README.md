# Documentazione italiana di Craft Anything

[README italiano](../../README.it.md) · [Documentazione originale](../localization.md)

Le guide indicano la revisione della propria fonte: `eef22259` per i riferimenti tecnici
originali, `58918ca` per la precedente proposta di localizzazione. Le correzioni emerse
dalla review sono indicate nelle guide interessate e applicate anche alle fonti inglesi.
Comandi, flag, id dei tool, nomi dei file, campi di configurazione e termini tecnici restano
in inglese. Le verifiche storiche indicate nelle guide sono quelle delle fonti: la traduzione
non equivale a una nuova prova con account, dispositivi o provider reali.
Le traduzioni sono assistite da AI; la revisione linguistica da parte di un madrelingua è pendente.

## Guide disponibili

| Guida | Contenuto |
|---|---|
| [Avvio, download e panoramica](../../README.it.md) | Installazione, modalità, workflow e pacchetti del progetto. |
| [Claude Code](claude-code.md) | Builder, MCP, approvazioni, Clean room, Flatpak e questioni aperte sui termini. |
| [Codex](codex.md) | Rilevamento, autenticazione, configurazione MCP, approvazioni e ripresa delle sessioni. |
| [GitHub Copilot](copilot.md) | ACP, modelli, ragionamento, contesto, tool consentiti, risultati e limiti verificati. |
| [Grok Build](grok.md) | Build Deep, accesso separato, modelli e restrizioni di chat e Clean room. |
| [OpenCode](opencode.md) | Versione V2, esecuzione locale e SSH, modelli, permessi e sessioni incomplete. |
| [Catalogo dei tool](tools.md) | I 311 tool dell’engine, con id invariati ed etichette italiane. |
| [Id dei tool](tool-ids.md) | Nomi stabili per MCP, CLI, agent e codice Rust. |
| [Licenze](licences.md) | Policy sulle dipendenze e generazione delle licenze di terzi. |
| [Formati dei file](file-formats.md) | Versioni, migrazioni, recupero e consegna delle risposte. |
| [Estendere il progetto](extending.md) | Tool, coding agent, plugin MCP/WASM, toolchain e livelli. |
| [Design system](design-system.md) | Scala, componenti, focus e regole delle schermate. |
| [Localizzazione](localization.md) | Cataloghi, lingue, chiavi, copertura e font. |
| [Release](releasing.md) | Pacchetti, verifiche prima della pubblicazione e follow-up dei ticket. |
| [Stato dei tool](tool-status.md) | Traduzione degli audit storici, con limiti e risultati originali. |
| [Contribuire](contributing.md) | Workflow di contribuzione e verifiche prima della review. |
| [Sicurezza](security.md) | Segnalazioni private e versioni supportate secondo la policy originale. |
| [Materiale per la review](review.md) | Guida in inglese per i maintainer, 148 proposte con riferimenti al codice e schermate. |

## Stato della localizzazione dell'interfaccia

In **Settings → General → Language** puoi scegliere **Italiano**. Questa PR riguarda
le guide: non modifica il catalogo incorporato nell'app, che conserva le 1.539 chiavi della
revisione di riferimento.

Le proposte per l'interfaccia sono in [craft-i18n #577](https://github.com/storytold/craft-i18n/pull/577):
368 righe nel catalogo centrale, formate da 219 valori rivisti, 148 proposte aggiuntive e una
correzione di significato per “Capture inventories”. Non diventano attive nell'app finché
non viene integrato il catalogo upstream. Il precedente TSV commentato app-local è stato rimosso
da questa PR. I selettori degli snapshot e il caso italiano del test lingua sono separati in
[#2608](https://github.com/storytold/craft-anything/pull/2608).

Il glossario proposto mantiene in inglese **Clean room**, **Deep**, **AI**, **build**, **builder**,
**engine**, **tool**, **coding agent**, **provider**, **target**, **workbench** e **runtime**.
Le azioni ordinarie usano il registro informale. La revisione madrelingua resta pendente.
Il [materiale per la review](review.md) distingue proposte, verifiche storiche e integrazione.

Le risposte AI, i testi dell'utente, le prove, i risultati grezzi e i report conservano la propria
lingua. CLI, MCP e dati salvati non diventano italiani cambiando la lingua dell'interfaccia.

## Registri originali e riferimenti normativi

I registri di progetto continuamente aggiornati restano in inglese e sono collegati direttamente:

- [Stato del progetto](../STATUS.md), [roadmap](../ROADMAP.md) e [storico](../roadmap-history.md).
- [Pitfalls: errori storici e relative correzioni](../pitfalls.md).

Anche [AGENTS.md](../../AGENTS.md), gli [standard condivisi](https://github.com/storytold/craft-contrib/tree/main/standards),
i testi delle licenze e gli [schemi JSON](../schemas/) restano i riferimenti originali.
Le guide italiane non modificano regole, licenze, schemi o stato delle verifiche.

Le guide inglesi possono essere aggiornate dopo la revisione indicata: confrontale prima di
usare opzioni introdotte più recentemente o di modificare l'integrazione.
