# Credits

**Songs.** The included pieces are by composers whose work is in the public domain (Bach, Beethoven, Grieg, Joplin, Mozart, Pachelbel, Rossini, Verdi), plus drum beats made for this app.

**Font.** [Inter](https://rsms.me/inter/), SIL Open Font License 1.1.

**Smart sorter.** `assets/known.bin` was built with `tools/make_db.py` from:

- [anime-offline-database](https://github.com/manami-project/anime-offline-database), Open Database License (ODbL) 1.0
- AnimeThemes tracker, BSD 3-Clause
- Spotify tracks dataset, CC0
- [TidyTuesday](https://github.com/rfordatascience/tidytuesday), CC0
- rwd-billboard-data
- `pokemon` npm package, MIT
- [corpora](https://github.com/dariusk/corpora), CC0

As it contains data from anime-offline-database, `known.bin` is offered under the ODbL 1.0 as well.
The app also downloads facts from [Wikidata](https://www.wikidata.org/) (CC0) while it runs.

**Libraries.** egui and eframe, serde, flate2, zip, roxmltree, rfd, qrcode and windows-sys. Their licenses are in their own packages.
