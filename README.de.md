<div align="center">

<img src="assets/logo.svg" alt="Logo von Hoerrohr" width="128">

# Hoerrohr

**Diktiere Claude Code auf einem entfernten Server, mit dem Mikrofon des Geräts vor dir.**

[English](README.md) · Deutsch

[Installation](#installation) · [Benutzung](#benutzung) · [Fehlerbehebung](#fehlerbehebung) · [So funktioniert es](#so-funktioniert-es)

</div>

Claude Code schreibt mit `/voice` nach Diktat, hört dabei aber auf den Rechner, auf dem es läuft.
Ein Server, den du per SSH erreichst, hat kein Mikrofon. Hoerrohr leiht ihm deins.

<img src="assets/how-it-works.de.svg" alt="Dein PC schickt den Ton des Mikrofons über SSH an hoerrohr sink auf dem Server. Von dort geht er an das Ersatz-arecord und weiter an Claude Code /voice. Der Server schickt START und STOP zurück." width="100%">

- **Klein und schnell:** eine Datei mit etwa einem halben Megabyte, in Rust geschrieben.
- **Privat:** Das Mikrofon ist nur offen, solange du diktierst. Hoerrohr speichert keinen Ton.
- **Nichts nach außen offen:** keine Ports, keine Tokens, keine Zusatzdienste. SSH übernimmt die
  Anmeldung.
- **Dasselbe Diktat:** Claude Code erkennt die Sprache selbst, genau wie mit einem Mikrofon vor Ort.

## Installation

| | Du brauchst |
| --- | --- |
| **Server** | Linux ohne Soundkarte, Claude Code |
| **Dein Gerät** | Windows, macOS, Linux oder ein iPhone oder iPad mit [iSH](https://ish.app) |
| **SSH** | `ssh meinserver` meldet sich per Schlüssel an, ohne nach einem Passwort zu fragen |

### 1. Auf dem Server

```sh
curl -fLo hoerrohr https://github.com/Werkstatt-76/hoerrohr/releases/latest/download/hoerrohr-linux-$(uname -m)
chmod +x hoerrohr
./hoerrohr install
```

Das legt `hoerrohr` und sein Ersatz-`arecord` in `~/.local/bin` ab. Es sagt dir, ob dieser Ordner in
deinem `PATH` noch an den Anfang muss.

### 2. Auf deinem Gerät

**Windows** (PowerShell):

```powershell
curl.exe -fLo hoerrohr.exe https://github.com/Werkstatt-76/hoerrohr/releases/latest/download/hoerrohr-windows-x86_64.exe
```

**Linux, und iSH auf iPhone und iPad:**

```sh
wget -O /usr/local/bin/hoerrohr https://github.com/Werkstatt-76/hoerrohr/releases/latest/download/hoerrohr-linux-$(uname -m)
chmod +x /usr/local/bin/hoerrohr
```

In iSH brauchst du außerdem `apk add openssh-client`. Unter Linux setzt du `sudo` vor beide Zeilen.

**macOS** (braucht [Rust](https://rustup.rs)):

```sh
cargo install --git https://github.com/Werkstatt-76/hoerrohr
```

### 3. Sprachtaste wählen

Über SSH tippt die voreingestellte Sprachtaste (Leertaste) auch Leerzeichen in deine Eingabe. Für
<kbd>Ctrl</kbd>+<kbd>Q</kbd> trägst du auf dem Server in `~/.claude/keybindings.json` ein:

```json
{
  "bindings": [
    {
      "context": "Chat",
      "bindings": { "space": null, "ctrl+q": "voice:pushToTalk" }
    }
  ]
}
```

## Benutzung

1. **Auf deinem Gerät** startest du Hoerrohr und lässt es laufen (unter Windows:
   `.\hoerrohr.exe meinserver`):

   ```sh
   hoerrohr meinserver
   ```

2. **In deiner gewohnten SSH-Sitzung** startest du `claude` und schaltest das Diktat ein:

   ```
   /voice tap
   ```

3. **Drücke <kbd>Ctrl</kbd>+<kbd>Q</kbd>, sprich, und drücke zum Beenden noch einmal.**

> [!IMPORTANT]
> Nimm `tap`, nicht Halten. Über SSH erfährt das Terminal nicht, wann du eine Taste loslässt.

Die Sprache des Diktats stellst du in Claude Code unter `/config` um.

### In einem einzigen Fenster

Mit `--shell` öffnet Hoerrohr deine gewohnte SSH-Sitzung selbst und arbeitet still dahinter. Wenn du
dich abmeldest, endet beides:

```sh
hoerrohr meinserver --shell
```

### Auf iPhone und iPad

iSH kommt nicht an das Mikrofon, Safari schon:

1. Führe in iSH `hoerrohr meinserver --shell` aus. Es zeigt einen Link an und kopiert ihn.
2. Öffne den Link in Safari, tippe auf **Mikrofon erlauben** und lass die Seite offen.
3. Geh zurück zu iSH. Deine SSH-Sitzung ist offen: Starte `claude` und diktiere. Für die Sprachtaste
   tippst du auf die Ctrl-Taste über der Tastatur und dann auf <kbd>Q</kbd>.

Die Seite schickt nur Ton, während du diktierst, und nur an Hoerrohr auf demselben Gerät.

> [!NOTE]
> Beim ersten Mal fragt iOS, ob iSH deinen Standort verwenden darf. Erlaube es: Sonst friert iOS iSH
> ein, während du in Safari bist, und die Seite lädt nie. Hoerrohr liest deinen Standort nie aus.
> Solange Hoerrohr läuft, zeigt iOS das Standortsymbol an.

### Optionen

| Befehl | Was er tut |
| --- | --- |
| `hoerrohr meinserver` | Verbindet, auch erneut, wenn die Verbindung abbricht |
| `hoerrohr meinserver --shell` | Öffnet zusätzlich deine SSH-Sitzung im selben Fenster |
| `hoerrohr --list` | Zeigt deine Mikrofone |
| `hoerrohr meinserver --device 3` | Nimmt Mikrofon 3 aus dieser Liste (nicht unter macOS) |
| `hoerrohr meinserver --web` | Nimmt das Mikrofon des Browsers, wie in iSH (nicht unter Windows) |
| `hoerrohr meinserver --from "<Befehl>"` | Nimmt den Ton von einem Programm: roh, 16 Bit mit Vorzeichen, 16 kHz, mono |

## Fehlerbehebung

| Was du siehst | Was hilft |
| --- | --- |
| `no microphone connected` | Starte `hoerrohr meinserver` auf deinem Gerät und warte auf `Connected to meinserver`. |
| Immer wieder `ssh could not connect` | Führe `ssh meinserver` allein aus. Es muss dich ohne Rückfrage anmelden. |
| Claude Code findet kein Mikrofon | Auf dem Server muss `command -v arecord` einen Pfad in `~/.local/bin` ausgeben. Wenn nicht, stell diesen Ordner in deinem `PATH` an den Anfang und starte `claude` neu. |
| Mit `--shell` wird nichts aufgenommen | Starte Hoerrohr ohne `--shell`: Dann zeigt es seine Meldungen. |
| Beim Diktieren erscheinen Leerzeichen | Die Leertaste ist noch die Sprachtaste. Siehe [Schritt 3](#3-sprachtaste-wählen). |
| `the page sent no audio` | Öffne den neuesten Link noch einmal und tippe auf **Mikrofon erlauben**. |
| Auf dem iPhone lädt die Seite nie | Erlaube iSH in den iOS-Einstellungen den Zugriff auf deinen Standort. Starte Hoerrohr dann neu und öffne den neuen Link. |
| Das falsche Mikrofon nimmt auf | Wähle mit `--list` und `--device` ein anderes. |

## So funktioniert es

Unter Linux ohne Soundkarte nimmt Claude Code auf, indem es das Programm `arecord` startet.
Hoerrohr setzt sein eigenes `arecord` an diese Stelle:

1. Du drückst die Sprachtaste, und Claude Code startet `arecord`.
2. Das Ersatz-`arecord` verbindet sich mit `hoerrohr sink`, und das schickt `START` an dein
   Gerät.
3. Dein Gerät öffnet das Mikrofon und schickt den Ton durch seine eigene SSH-Verbindung.
4. Du drückst die Taste noch einmal. `STOP` geht zurück, und dein Gerät schließt das
   Mikrofon.

Die Einzelheiten stehen in [SYSTEM.md](SYSTEM.md) (Englisch).

> [!NOTE]
> Dass Claude Code `arecord` nutzt, ist nicht dokumentiert. Ein Update kann Hoerrohr also außer
> Betrieb setzen. Zuletzt geprüft mit Claude Code 2.1.319.

<details>
<summary><b>Warum nicht <code>ssh -R</code>?</b></summary>

<br>

Eine umgekehrte Portweiterleitung liegt nahe. In unseren Tests hat das in Windows eingebaute
OpenSSH (9.9) die weitergeleitete Verbindung in einer interaktiven Sitzung aber nur geöffnet und
keine Daten übertragen. Eine eigene SSH-Verbindung nur für den Ton umgeht das Problem.

</details>

<details>
<summary><b>Deinstallation</b></summary>

<br>

Auf dem Server:

```sh
~/.local/bin/hoerrohr uninstall
```

Auf deinem Gerät löschst du die Datei. Auf einem Mac führst du `cargo uninstall hoerrohr` aus.

</details>

## Entwicklung

```sh
cargo run -- meinserver  # ausprobieren
scripts/check.sh         # alle Prüfungen und Tests
scripts/build.sh         # die Programme, nach dist/
```

Die Tests ersetzen `ssh` und das Mikrofon und brauchen deshalb weder Netz noch Soundkarte.
[CLAUDE.md](CLAUDE.md) enthält die Regeln und eine Karte des Codes (Englisch).

## Lizenz

[MIT](LICENSE). Gebaut von [Werkstatt 76](https://werkstatt-76.de) in Karlsruhe. Nicht mit Anthropic
verbunden.
