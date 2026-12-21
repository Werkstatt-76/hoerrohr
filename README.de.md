<div align="center">

<img src="assets/logo.svg" alt="Logo von Hoerrohr" width="128">

# Hoerrohr

**Diktiere Claude Code auf einem entfernten Server, mit dem Mikrofon des PCs vor dir.**

[English](README.md) · Deutsch

[Installation](#installation) · [Benutzung](#benutzung) · [Fehlerbehebung](#fehlerbehebung) · [So funktioniert es](#so-funktioniert-es)

</div>

Claude Code schreibt mit `/voice` nach Diktat, hört dabei aber auf den Rechner, auf dem es läuft.
Ein Server, den du per SSH erreichst, hat kein Mikrofon. Hoerrohr leiht ihm deins.

<img src="assets/how-it-works.de.svg" alt="Dein PC schickt den Ton des Mikrofons über SSH an hoerrohr-sink auf dem Server. Von dort geht er an das Ersatz-arecord und weiter an Claude Code /voice. Der Server schickt START und STOP zurück." width="100%">

- **Privat:** Das Mikrofon ist nur offen, solange du diktierst. Hoerrohr speichert keinen Ton.
- **Nichts nach außen offen:** keine Ports, keine Tokens, keine Zusatzdienste. SSH übernimmt die
  Anmeldung.
- **Dasselbe Diktat:** Claude Code erkennt die Sprache selbst, genau wie mit einem Mikrofon vor Ort.

## Installation

| | Du brauchst |
| --- | --- |
| **Server** | Linux ohne Soundkarte, Python 3, Claude Code |
| **PC** | Windows, macOS oder Linux, Python 3.10 oder neuer, ein Mikrofon |
| **SSH** | `ssh meinserver` meldet sich per Schlüssel an, ohne nach einem Passwort zu fragen |

### 1. Auf dem Server

```sh
git clone https://github.com/Werkstatt-76/hoerrohr
hoerrohr/install-server.sh
```

Behalte den geklonten Ordner: Die Installation verlinkt `arecord` und `hoerrohr-sink` von dort nach
`~/.local/bin`. Sie warnt dich, wenn dein `PATH` ein anderes `arecord` zuerst finden würde.

### 2. Auf deinem PC

```sh
pip install git+https://github.com/Werkstatt-76/hoerrohr
```

### 3. Sprachtaste wählen

Über SSH tippt die voreingestellte Sprachtaste (Leertaste) auch Leerzeichen in deine Eingabe. Für
<kbd>Alt</kbd>+<kbd>K</kbd> trägst du auf dem Server in `~/.claude/keybindings.json` ein:

```json
{
  "bindings": [
    {
      "context": "Chat",
      "bindings": { "space": null, "meta+k": "voice:pushToTalk" }
    }
  ]
}
```

## Benutzung

1. **Auf deinem PC** startest du Hoerrohr und lässt es laufen:

   ```sh
   hoerrohr meinserver
   ```

2. **In deiner gewohnten SSH-Sitzung** startest du `claude` und schaltest das Diktat ein:

   ```
   /voice tap
   ```

3. **Drücke <kbd>Alt</kbd>+<kbd>K</kbd>, sprich, und drücke zum Beenden noch einmal.**

> [!IMPORTANT]
> Nimm `tap`, nicht Halten. Über SSH erfährt das Terminal nicht, wann du eine Taste loslässt.

Die Sprache des Diktats stellst du in Claude Code unter `/config` um.

### Optionen

| Befehl | Was er tut |
| --- | --- |
| `hoerrohr meinserver` | Verbindet, auch erneut, wenn die Verbindung abbricht |
| `hoerrohr --list` | Zeigt deine Mikrofone |
| `hoerrohr meinserver --device 3` | Nimmt Mikrofon 3 aus dieser Liste |

## Fehlerbehebung

| Was du siehst | Was hilft |
| --- | --- |
| `no microphone connected` | Starte `hoerrohr meinserver` auf deinem PC und warte auf `Connected to meinserver`. |
| Immer wieder `ssh ended` | Führe `ssh meinserver` allein aus. Es muss dich ohne Rückfrage anmelden. |
| Claude Code findet kein Mikrofon | Auf dem Server muss `command -v arecord` einen Pfad in `~/.local/bin` ausgeben. Wenn nicht, stell diesen Ordner in deinem `PATH` an den Anfang und starte `claude` neu. |
| Beim Diktieren erscheinen Leerzeichen | Die Leertaste ist noch die Sprachtaste. Siehe [Schritt 3](#3-sprachtaste-wählen). |
| Das falsche Mikrofon nimmt auf | Wähle mit `--list` und `--device` ein anderes. |

## So funktioniert es

Unter Linux ohne Soundkarte nimmt Claude Code auf, indem es das Programm `arecord` startet.
Hoerrohr setzt sein eigenes `arecord` an diese Stelle:

1. Du drückst die Sprachtaste, und Claude Code startet `arecord`.
2. Das Ersatz-`arecord` verbindet sich mit `hoerrohr-sink`, und das schickt `START` an deinen PC.
3. Dein PC öffnet das Mikrofon und schickt den Ton durch seine eigene SSH-Verbindung.
4. Du drückst die Taste noch einmal. `STOP` geht zurück, und dein PC schließt das Mikrofon.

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
rm ~/.local/bin/arecord ~/.local/bin/hoerrohr-sink
```

Auf deinem PC:

```sh
pip uninstall hoerrohr
```

</details>

## Entwicklung

```sh
pip install -e ".[test]"
python -m pytest
```

Die Tests ersetzen `ssh` und das Mikrofon (durch einen 440-Hz-Ton) und brauchen deshalb weder Netz
noch Soundkarte.

## Lizenz

[MIT](LICENSE). Gebaut von [Werkstatt 76](https://werkstatt-76.de) in Karlsruhe. Nicht mit Anthropic
verbunden.
