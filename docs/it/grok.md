# Grok Build

[English](../grok.md) · [Indice italiano](README.md)

Traduzione della guida alla revisione `eef22259`. Versioni, date ed esiti delle verifiche sono
quelli della fonte e non nuove esecuzioni di questa traduzione.

Craft Anything può usare Grok Build CLI installata per una build Deep tramite Agent Client
Protocol (ACP). È un'integrazione distinta dall'API xAI. Quando `XAI_API_KEY` è impostata,
Settings → AI offre anche **xAI (Grok)** come server compatibile OpenAI per le domande.

## Configurazione

1. Installa Grok Build. Il programma è `grok`, normalmente in `~/.grok/bin`, oppure
   `%USERPROFILE%\.grok\bin`. Craft Anything cerca anche lì quando l'avvio desktop non include
   la directory nel `PATH`.
2. Accedi con `grok login`. Grok conserva l'accesso in `auth.json`. Craft Anything controlla
   soltanto l'esistenza del file, senza leggerlo o accedere al posto tuo. Se `auth.json` esiste
   sotto `GROK_HOME`, o sotto `~/.grok` quando la variabile è assente, l'app considera Grok
   autenticato. Un file mancante equivale a stato sconosciuto: la build parte comunque e Grok
   segnala l'eventuale problema di autenticazione. `XAI_API_KEY` è separata; Grok può usarla in
   assenza di `auth.json`. Il rilevamento in Settings → AI legge quella variabile e il backend
   API xAI può usarla. L'adapter Grok Build non legge la chiave.
3. In Settings → AI rileva e aggiungi **Grok Build**, poi sceglilo per **Build with this**.
   Chat e domande sono rifiutate. Se `grok` è altrove, scegli il programma con **Choose...**.

Voce equivalente in `config.toml`:

```toml
[[ai.backends]]
name = "Grok Build"
kind = "agent_cli"
model = "grok"
enabled = true
```

`model` identifica l'agent. ACP è attivo per questo agent. Non impostare `acp = false` o un
host SSH: vengono rifiutati invece di aprire la TUI interattiva, che non può chiedere il consenso
a Craft Anything. Anche `args` aggiuntivi sono rifiutati: comparirebbero prima di `agent` e
potrebbero richiedere un'approvazione generale. Non esiste un override della directory:
si usa l'accesso che Grok ha già su questo computer.

## Comando eseguito

Una build Deep avvia:

```sh
grok agent --model <cli_model> --no-leader --reasoning-effort <level> stdio
```

`--model` e `--reasoning-effort` sono omessi se non li hai scelti. `--no-leader` viene sempre
passato, così l'esecuzione non si collega a una sessione Grok già aperta. `stdio` viene per ultimo.
Craft Anything non passa `--always-approve`.

`--model` è visibile all'avvio, ma `session/new` torna al modello salvato in Grok.
Craft Anything applica nuovamente la scelta con `session/set_config_option` prima che la sessione
sia pronta. Imposta poi il reasoning effort, perché un cambio di modello può azzerarlo.
Il valore trasmesso è una stringa, come `"grok-4.6"` o `"low"`, non un oggetto annidato.
Se la sessione ha già il valore richiesto, la chiamata viene saltata.

## Modello e ragionamento

Usa il selettore condiviso di modello e **Thinking depth** in Settings → AI → **Change...**,
oppure imposta `cli_model` e `cli_thinking` sulla stessa voce del backend. L'elenco viene dai
modelli annunciati dalla sessione. Non esiste una voce `auto` o un controllo della finestra di
contesto: Grok non li annuncia e inventare livelli Standard/Extended sarebbe scorretto.
I livelli di ragionamento sono quelli del modello, come `low`, `medium`, `high` e `xhigh`.
Un livello non elencato viene rifiutato. I valori precedenti `cli_reasoning_effort` o `effort`
restano utilizzabili se `cli_thinking` è assente.

```toml
cli_model = "grok-4.6"
cli_thinking = "low"
```

Il rilevamento non invia prompt. Apre una sessione per il tempo necessario a leggere la lista e
applicare `cli_model`, così le opzioni di ragionamento corrispondono a quel modello.
Questa lettura non è un'esecuzione di domanda: il rifiuto descritto sotto non la riguarda.

## Tool, MCP e Clean room

Le build collegano il server MCP di Craft Anything in `session/new`, come server stdio chiamato
`craft-anything`, con `"type": "stdio"`: Grok rifiuta un oggetto server privo di tipo.
Il campo viene inviato soltanto a Grok. Grok mantiene anche i server MCP della configurazione
dell'utente. Craft Anything non la modifica e non può disabilitare quei server per una sola
esecuzione.

Clean room, chat Deep e domande sono rifiutate prima di avviare Grok. `grok agent` non accetta
`--permission-mode`, `--deny` o `--disallowed-tools`; quelle opzioni non limitano l'agent quando
sono messe prima di `agent`. Le letture native non chiedono permesso, quindi Clean room non può
escludere l'originale. Una domanda non deve cambiare file. La chat Deep deve limitarsi all'analisi,
ma un permesso salvato o un'impostazione always-approve potrebbe modificare file senza richiesta:
anche quel limite non è garantibile.

Una build Deep è consentita: può leggere, e una modifica è sottoposta ad approvazione soltanto
quando Grok invia `session/request_permission`. Una configurazione Grok che approva tutti i tool
continua quindi a modificare senza chiedere. Craft Anything non passa `--always-approve` e non
sostituisce la configurazione dell'utente per forzare una richiesta.

## Verifiche riportate dalla fonte

Con Grok Build 1.0.77 sono stati verificati `initialize`, `session/new` e
`session/set_config_option`: il model id stringa resta applicato, mentre il flag CLI `--model`
non sopravvive a `session/new`. `--reasoning-effort` dopo `agent` resta valido e viene inviato di
nuovo dopo un cambio di modello. Test unitari con agent simulato coprono ordine degli argomenti,
payload server `type: stdio` e coda delle configurazioni.

Una build Deep live è stata eseguita il 6 novembre 2026 con Grok Build 1.0.77. Il turno è terminato
in circa 30 secondi; una chiamata di tool nominava il server `craft-anything` o
`core_session_show`, e una richiesta di permesso è stata autorizzata. La prova usava un
`GROK_HOME` temporaneo con `ui.permission_mode` impostato ad `ask` e un symlink al file di accesso
esistente. Quel file non è stato letto e la configurazione personale di Grok è rimasta invariata.
Una configurazione che approva ogni tool non invia la richiesta. Copilot, Gemini e Maki non sono
stati verificati live con `"type": "stdio"`: il campo rimane riservato a Grok. Clean room e chat
Deep non sono state provate live, perché tali esecuzioni sono rifiutate.
