# JJS Music Player

A Windows app that plays songs on the **piano** and the **drums** in the Roblox game **JJS (Jujutsu Shenanigans)**.
Pick a song, click into the game, press your hotkey. The app presses the right keys for you.

![The piano, with falling notes](docs/piano.png)

## Install

1. Download [**Install Music Player.exe**](../../raw/main/Install%20Music%20Player.exe).
2. Open it. It asks where to install and shows at the end where every file is.
3. Start Music Player.

No administrator rights are needed. The installer isn't signed, so Windows may show a blue "Windows protected your PC" window. **More info**, then **Run anyway** continues.

## Play in the game

1. Sit down at the piano or the drums in JJS.
2. Choose a song in Music Player. New installs start with the piano.
3. Go back to Roblox and press the start hotkey. You choose the hotkeys in **Settings, Keys**.
4. Press the stop hotkey to stop.

**Listen** plays a song on your PC only, without pressing any keys.

| Instrument | Keys |
| --- | --- |
| Piano, 61 keys | `1` to `0`, then `q` to `m`. Black keys use `Shift`. |
| Drums | `H` crash, `J` hi-hat, `K` ride, `A` snare, `W` `S` `D` toms, `C` kick |

The drum keys can be changed in the settings.

## What it can do

- **Any song on both instruments.** MIDI, MusicXML, ABC, osu!, Clone Hero charts, piano sheets and macro files work. Piano songs become drum beats and the other way round.
- **Easy, Normal and Full** versions of each song, plus speed, pitch, melody only and more.
- **Humanoid** plays with small human timing differences.
- **92 effects**, such as swing, echo, music box and turning major into minor.
- **110 tools** with a search: press `Ctrl + K`.
- **Practice.** Play along yourself and get points.
- **Beat maker, loop station, recorder and note editor.**
- **Playlists** with their own folders, favorites, queue and a smart sorter that groups songs by anime, game, film or artist.
- **Mini player** and a **phone remote**.
- **68 options** for the falling notes, playing, practice and the window.

The whole list of what's new in version 4 is in [FEATURES.md](FEATURES.md).

![Effects](docs/effects.png)
![Beat maker](docs/beat.png)

## Where are my files?

All in the folder you chose while installing:

| File | What it is |
| --- | --- |
| `Music Player.exe` | The app |
| `songs` | Your songs. Put new files here or drop them into the window. |
| `songs\Playlists` | One folder for each playlist |
| `settings.json`, `library.json` | Settings, favorites and play counts |

Uninstalling keeps your songs and settings.

## Good to know

- The app only sends key presses, like a macro keyboard. It doesn't read or change the game. Automatic key presses can still be against the rules of Roblox or of a game, so **use it at your own risk**.
- It goes online for the song search and to download facts for the smart sorter from Wikidata.
- This is a fan project. It isn't connected to Roblox or to the makers of Jujutsu Shenanigans.

## Build it yourself

Install [Rust](https://rustup.rs), then:

```
cargo build --release
```

For the installer, install [Inno Setup 6](https://jrsoftware.org/isinfo.php) and run `ISCC installer\installer.iss`.
`cargo test` runs on Linux only.

Credits and data sources: [docs/CREDITS.md](docs/CREDITS.md)
