# GitHub Copilot

[English](../copilot.md) · [Indice italiano](README.md)

Traduzione della guida alla revisione `eef22259`. Versioni e verifiche live sono quelle riportate
dalla fonte, non nuove esecuzioni effettuate per questa traduzione.

Craft Anything può usare GitHub Copilot CLI installata per analisi e build tramite
Agent Client Protocol (ACP).

## Configurazione

1. Installa Copilot CLI standalone seguendo le
   [istruzioni GitHub](https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/install-copilot-cli).
2. Nel tuo terminale esegui `copilot login` e completa l'accesso GitHub. Autenticazione,
   conservazione e rinnovo delle credenziali sono gestiti dalla CLI. Craft Anything non legge
   il suo archivio di credenziali, non raccoglie una chiave Copilot e non offre un proprio login.
   Riprova dopo l'accesso; se l'autenticazione continua a fallire, riavvia Craft Anything.
3. In Settings > AI rileva e aggiungi **GitHub Copilot**, quindi sceglilo per la chat o per
   **Build with this**. Se è installato fuori dai percorsi cercati, seleziona l'eseguibile con
   **Choose...**.

La voce equivalente in `config.toml` è:

```toml
[[ai.backends]]
name = "GitHub Copilot"
kind = "agent_cli"
model = "copilot"
enabled = true
```

ACP si attiva automaticamente per questo provider. Non impostare `acp = false` o un host SSH:
queste configurazioni vengono rifiutate, senza ripiegare su una CLI interattiva. Sono rifiutati
anche `args` aggiuntivi, che potrebbero sovrascrivere configurazione dei tool o autenticazione.

`model` identifica l'agent. Per scegliere un modello usa il selettore nell'app oppure `cli_model`
nella stessa voce del backend. Senza override compare **Model default**, che rispetta la scelta
della CLI. Il selettore offre `auto` e i modelli annunciati da una nuova sessione ACP.
Il rilevamento ha una scadenza e richiede una CLI pronta e autenticata. Diritti dell'account,
accesso ai modelli, policy dell'organizzazione e fatturazione restano responsabilità di GitHub:
un abbonamento Copilot non equivale a un utilizzo API illimitato.

## Contesto e ragionamento

Copilot usa lo stesso selettore del modello e di **Thinking depth** di OpenCode. In Settings > AI
scegli **Change...**, modello e profondità annunciata, quindi **Apply**. Il cambio di modello
ricarica i metadati su un worker; risultati obsoleti e scelte non supportate vengono rifiutati.
Catalogo condiviso e salvataggio validato usano `AgentModel`, `ModelContext`, `cli_thinking`,
`ai_models_list` e `ai_model_set`: non esiste un secondo percorso di selezione riservato a Copilot.

**Context window** resta un controllo Copilot separato e sempre visibile. Si carica automaticamente
e salva subito, senza cambiare la profondità del ragionamento. Resta visibile durante il caricamento
e negli errori riprovabili. Un cambio di modello cancella il vecchio override del contesto.

- **Default** eredita l'impostazione di Copilot CLI. È diverso dal livello di effort esplicito `none`.
- **Standard** passa `--context default`; **Extended** passa `--context long_context`. I limiti
  in token dipendono dal modello. Il selettore conserva le etichette dichiarate, quando disponibili.
  La CLI 1.0.105 non annuncia limiti numerici nei metadati ACP iniziali: vengono quindi mostrati
  i livelli, senza inventare un numero di token.
- Il ragionamento usa le opzioni ACP `reasoning_effort` del modello. Nella verifica riportata,
  GPT-6 Luna annunciava `none`, `low`, `medium`, `high`, `xhigh` e `max`. La CLI può accettare una
  gamma complessiva più ampia, ma il selettore non offre livelli omessi dal modello. Sono livelli
  di effort nominati, non un budget numerico configurabile di token di ragionamento.

Le opzioni salvate sono campi tipizzati del backend, non argomenti aggiuntivi senza restrizioni:

```toml
cli_model = "gpt-6-luna"
cli_context = "long_context"
cli_thinking = "xhigh"
```

Inseriscile nella stessa voce del backend. Le impostazioni precedenti `cli_reasoning_effort` ed
`effort` restano fallback finché non salvi il selettore condiviso di modello e ragionamento:
quel salvataggio cancella i vecchi override. `cli_thinking = "none"` è diverso dall'assenza del
campo. Le modifiche dalla GUI si applicano al turno di chat o alla build/continuazione successiva,
non a metà di un turno attivo. Il rilevamento dei modelli non invia prompt e non gira sul thread UI.

Le stesse capacità sono disponibili senza GUI:

```sh
craft-anything-cli ai-models-list --name "GitHub Copilot"
craft-anything-cli ai-model-set --name "GitHub Copilot" --model gpt-6-luna --thinking xhigh
craft-anything-cli ai-model-options-show --backend "GitHub Copilot"
craft-anything-cli ai-model-options-set --backend "GitHub Copilot" --expected-cli-model gpt-6-luna --context long_context
```

Il tool che mostra il contesto restituisce `cli_model` corrente e scelte supportate. Passa quel
modello come `expected_cli_model` al salvataggio: se è cambiato, il salvataggio viene rifiutato
anziché applicare scelte obsolete. Se il backend eredita il modello della CLI, la guardia è null.
Il tool di scrittura accetta contesto null per ripristinare il default. Modello e ragionamento
passano dalla validazione condivisa `ai_model_set`; il tool del solo contesto non modifica il
ragionamento. Il rilevamento delle opzioni segue il token di cancellazione del chiamante anche
prima dell'avvio della CLI. Gli avvisi nominano l'agent configurato, senza presumere OpenCode.

## Tool e permessi

Chat e build usano un'allowlist esplicita dei tool MCP integrati dell'engine e dell'AI di Craft
Anything. I tool nativi Copilot per file, shell, web e delega non sono esposti. Il server MCP
applica Clean room o Deep; i tool di build mantengono policy di approvazione e inbox di Craft
Anything. I server MCP integrati in Copilot e il caricamento di istruzioni personalizzate sono
disabilitati per queste esecuzioni. Configurazione e credenziali della CLI dell'utente non vengono
riscritte.

L'adapter passa `--additional-mcp-config` soltanto per la sessione, con il comando installato
`craft-anything-cli mcp`, indagine e inbox. La CLI 1.0.105 non esponeva il server di prova quando
veniva fornito soltanto tramite `session/new` di ACP: perciò vengono usate entrambe le forme.

Le domande su una build iniziano una nuova sessione; non caricano o modificano la sessione del
builder e non collegano server MCP. In Deep possono usare soltanto `view`, `glob` e `grep`.
In Clean room non hanno tool. `--available-tools=` vuoto ripristina i default della CLI:
per il caso senza tool viene quindi autorizzato soltanto `ask_user`, poi disabilitato con
`--no-ask-user`.

I processi usano il supervisore della piattaforma, output limitato e una scadenza temporale.
Stop invia la cancellazione ACP; eliminare la conversazione termina il gruppo di processi.
Le build controllano la CLI complementare prima di avviarsi. Le sessioni sono caricate soltanto
se l'agent dichiara la capacità; dopo un errore ACP iniziale puoi riprovare dopo l'accesso.

## Target e risultati

Le chat con agent locali usano la stessa indagine salvata dell'app. Se non è aperto un progetto
`.cany`, il worker crea un'indagine nella directory di configurazione e conserva prove, incognite
e memoria correnti prima di avviare MCP. I metadati dei target aperti sono passati al figlio:
al massimo gli ultimi 128, ripristinando per ultimo quello attivo, come richiesto dal ricevente.
Deep riapre e verifica i file; Clean room condivide metadati senza leggere i contenuti.

Al confine tra turni, cambiare progetto, target aperti, target attivo o modalità di analisi
aggiorna la connessione MCP. Una sessione agent salvata viene mantenuta soltanto nello stesso
progetto. Fine del tool e fine del turno ricaricano prove e risultati condivisi su un worker;
la UI disegna lo snapshot in cache, senza leggere file durante il rendering. Anche gli agent di
rebuild ricevono i target all'avvio e aggiornano l'indagine condivisa prima degli eventi di
completamento destinati all'app. Un errore di aggiornamento viene registrato senza interrompere
il turno del builder.

Il pannello **Evidence** del workbench elenca i risultati registrati (`fnd_1`, `fnd_2`, ...), le
affermazioni, la confidenza e i riferimenti alle prove. Sono distinti dai record di prova
`ev_...`. Gli agent li leggono con `core_investigation_show`, registrano una risposta consolidata
con `core_finding_record` e la correggono con `core_finding_edit`. Le correzioni mantengono l'id,
richiedono prove valide e possono rifiutare un `based_on_revision` obsoleto. Omettere `confidence`
conserva la confidenza; fornirla la sostituisce.

Ogni processo che scrive un'indagine di progetto mantiene lo stesso file lock del sistema
operativo durante caricamento, controllo revisione, modifica e scrittura dello stato strutturato
e dei rendering Markdown. L'attesa è cancellabile e scade dopo dieci secondi. Due modifiche basate
sulla stessa revisione non possono riuscire entrambe. Uno stato malformato viene rifiutato,
anziché sostituito con un'indagine vuota. Il lock si libera alla chiusura dell'handle, anche
quando il processo termina.

Un processo MCP più vecchio, avviato senza progetto, può avere risultati soltanto in memoria.
Prima di chiudere la conversazione chiedigli di esportare indagine o report in un file:
il nuovo percorso di progetto condiviso non recupera automaticamente quei record di sessione.

## Verifiche e limiti

- I test unitari coprono rilevamento/instradamento, modelli e parsing del catalogo, permessi,
  caricamento delle sessioni, cancellazione, istruzioni di accesso esterno e opzioni non sicure.
- Copilot CLI 1.0.105 è stata controllata con home isolata, server MCP sintetico e modello
  compatibile OpenAI fittizio su loopback: il modello riceveva esattamente i tool consentiti per
  analisi, entrambe le modalità di build ed entrambe le modalità di domanda. Nessun account
  reale o modello in hosting era coinvolto.
- Il test di compatibilità facoltativo richiede Node.js per la fixture MCP sintetica, non per
  l'app. Comando:
  `cargo test -p craft-anything-ai copilot_cli_enforces_mcp_only_and_empty_tool_filters -- --ignored`.
- L'utente dell'app ha confermato build autenticate, rilevamento dei modelli per l'account e
  ripresa di sessioni reali. GitHub descrive ACP come public preview.
- Il passaggio dei target ha test MCP di processo in entrambe le modalità. Correzione e
  persistenza dei risultati hanno test dell'engine; un test UI headless verifica id e testi.
  L'utente ha confermato il workflow autenticato live dal target al risultato.
- Regressioni con processi distinti verificano append concorrenti, rifiuto di revisioni obsolete
  e corrispondenza dei file renderizzati. Esistono test per cancellazione/timeout dei lock e
  conservazione dello stato malformato. Il selettore condiviso ha test isolati di catalogo,
  persistenza e GUI headless; dopo il rebase non è stata eseguita un'altra prova con account reale.
- I totali di utilizzo ACP non sono disponibili qui: il flusso di attività lo dichiara e non
  inventa costi in dollari. Consulta Copilot CLI per utilizzo e fatturazione.
- Le domande usano il contesto corrente del progetto, senza creare una copia della conversazione
  del builder. Le note successive aspettano il confine tra turni: l'hook di Claude Code per
  le note durante un tool non ha ancora un equivalente qui.
- L'allowlist comprende i tool integrati dell'engine e dell'AI, non quelli dei plugin runtime.
  Prima di estenderla serve un test completo delle restrizioni.

Riferimento: [documentazione del server ACP GitHub](https://docs.github.com/en/copilot/reference/copilot-cli-reference/acp-server).
