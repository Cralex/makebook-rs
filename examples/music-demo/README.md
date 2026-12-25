# Music demo

A small book that shows the GBA reader's music: a cover song, play links,
and background music that starts and stops at set places in the text.

```sh
cargo run --release -- book build examples/music-demo/music-demo.txt \
    -o music-demo.gba --title "Music demo" --author "makebook-rs" --fix-midi
```

`--fix-midi` converts the songs without Makebook's MIDI bugs. Without it,
Ode to Joy plays about 8% fast, as it would in a Makebook book: Makebook
misreads its tempo event.

The songs are made by `make-midis.py` (run it again to remake them):

- `ode.mid`: Ode to Joy (Beethoven, public domain) for piano, bass,
  strings and drums.
- `tour.mid`: a phrase in each of the reader's 16 instrument families,
  then each drum.

`makebook song render --fix-midi examples/music-demo/tour.mid tour.wav`
plays a song through the reader's player into a WAV file.
