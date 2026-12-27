# Inventory of the recordings the research notes use

- **Checked:** 2026-12-27.
- **Sources:** every Markdown note in `docs/research/`; public downloads from nordkeyboards.com, bonedo.de and amazona.de into a scratch directory outside the repository (never committed, nothing run from them).
- **Question:** which recordings does the project use, where does each come from, what was it used for, and can it be checked again?

Data: [file list with size and SHA-256](data/recording-inventory-files.csv), [video, forum and SoundCloud links with the notes that cite them](data/recording-inventory-links.csv). Tool: [`tools/recording_inventory.py`](../../tools/recording_inventory.py).

```text
python tools/recording_inventory.py links docs/research                 # the links CSV
python tools/recording_inventory.py files LIST.tsv                      # set, page, url, path
python tools/recording_inventory.py verify docs/research/data/recording-inventory-files.csv DIR
```

**The owner's shared folder** was listed and downloaded for s3 with the owner's approval (2026-12-27). Files that exist only on the owner's computer are not hashed here.

A checksum here is of the file the vendor or publisher served on 2026-12-26 or 27. It does not prove that an earlier note measured the same bytes, except where that note recorded its own checksum.

## 1. Public files, hashed

| Set | Files | Where | Used for | Notes |
|---|---:|---|---|---|
| `piano-library` | 137 | Nord Piano Library pages | Held notes, key-off, pedal events, harpsichord | [web-recordings-piano-fx](web-recordings-piano-fx.md), [library-demos-harpsichord-pedal](library-demos-harpsichord-pedal.md) |
| `signature-bank` | 95 | Nord signature sound bank pages | Core against LLE, reverb tails, pedal events | [signature-bank-demos](signature-bank-demos.md), [piano-pedal-noise-compare](piano-pedal-noise-compare.md), [web-recordings-piano-fx](web-recordings-piano-fx.md) |
| `collection` | 212 | Nord sound collection pages | Sample and electric piano comparisons | [collection-demos](collection-demos.md), [ep-classics-demos](ep-classics-demos.md), [swing-mellotron-demos](swing-mellotron-demos.md), [web-recordings-piano-fx](web-recordings-piano-fx.md) |
| `bonedo` | 36 | [Bonedo review](https://www.bonedo.de/artikel/clavia-nord-stage-4-test/) | Looked for reverb and level material | [more-recordings](more-recordings.md), [synth-recordings-web-hunt](synth-recordings-web-hunt.md) |
| `amazona` | 13 | Amazona sound design [part 1](https://www.amazona.de/sounddesign-am-nord-stage-4-teil-1/), [part 2](https://www.amazona.de/sounddesign-am-nord-stage-4-teil-2/) | Synth Unison and Drive candidates | [synth-recordings-web-hunt](synth-recordings-web-hunt.md) |

A set lists every demo file of its pages that was fetched, which can be more than a note measured.

## 2. Videos

The links CSV lists each video with the notes that cite it. **None is hashed here:** YouTube refuses downloads from the cloud container. Copies that earlier sessions analysed sat in git-ignored `.reference/` directories on the owner's computer; [ref-video-z0uqu](ref-video-z0uqu.md) records sizes for one of them. Some ids are search leads that no note measured.

## 3. The owner's shared folder

[82 files with size and SHA-256](data/recording-inventory-owner.csv): 36 organ presets, 18 programs, 20 mp3, 2 WAV, 3 videos, 2 audio tracks and 1 subtitle file. Download notes, a manifest and a base64 copy of one audio track are not listed. The `page` column is the forum thread of each file, taken from the folder's own download notes. Forum pages were not opened by an agent (the forum's robots rules).

```text
python tools/recording_inventory.py verify docs/research/data/recording-inventory-owner.csv DIR
```

| Check | Result |
|---|---|
| Checksums already recorded in notes (`A_Thousand_Miles`, `Man_mirror`, `French4.mp3`, `Clav_Key_Off.mp3`) | Match |
| `French4.mp3` against the vendor's public file | Same bytes |
| `B3 Allman.ns4o` at the folder's top level | Same bytes as the copy of thread 23897 |
| Triple Pedal 2 videos, audio and subtitles | No link recorded (a YouTube video, per the files) |
| `IMG_0158.mov` ([recording-sources-pedal-harpsichord](recording-sources-pedal-harpsichord.md)) | Not in the folder |

Which note used which thread:

| Threads | Note |
|---|---|
| 24443, 27487 | [forum-two-grands-reverb-smp](forum-two-grands-reverb-smp.md) |
| 26947, 26877, 24461, 24350 | [forum-threads-26947-26877-24461-24350-hardware](forum-threads-26947-26877-24461-24350-hardware.md) |
| 26465, 26468 | [forum-synth-pairs-law-hall-unison](forum-synth-pairs-law-hall-unison.md) |
| 23897 | [organ-forum-b3-c2-hardware](organ-forum-b3-c2-hardware.md) |
| 5278 | [recording-sources-pedal-harpsichord](recording-sources-pedal-harpsichord.md) |
| 23729, 23867, 24266, 26030, 26120, 26752 | No note names these files |

## 4. Source not recorded

The note gives no public link for these, and no file of these names is in the shared folder. Only the owner can say where they came from. (The `Piano-Strings` and `Fix You` files of [hw-clips-piano-strings-organ](hw-clips-piano-strings-organ.md) have the names of files in threads 24350 and 26877; the note records no checksum to compare.)

| Material | Note |
|---|---|
| `Somebody told Ld`, `Ohne dich` programs and mp3 | [forum-lead-pad-hardware-vs-models](forum-lead-pad-hardware-vs-models.md) |
| `Resonance` and `Hey Brother` programs and mp3 | [forum-resonance-hey-brother-hardware](forum-resonance-hey-brother-hardware.md) |
| Three programs and four mp3 | [forum-three-programs-hardware-vs-models](forum-three-programs-hardware-vs-models.md) |
| Chorus comparison video (`chorus-nord-vs-ultimate-pianos2`) | [fx-chorus-hw-clip](fx-chorus-hw-clip.md) |

## 5. What is still missing, per open bean

As the beans stood on 2026-12-27.

| Bean | Missing recording |
|---|---|
| `ns4-zf7l` | One piano key held 10 s or more, dry, and its release |
| `ns4-vkfv` | Stage and Hall reverb alone on a known program, one chord released |
| `ns4-i0c8` | One note at four known velocities, line outputs (no USB audio) |
| `ns4-lvc1` | Organ, piano and synth at a known fader and master position through a calibrated interface; key click |
| `ns4-pdnr` | Sustain pedal down and up with no notes, line outputs, and the `.npdl` file name |
| `ns4-om1b`, `ns4-dxud` | One dry wave at Unison 0, 1, 2, 3 |
| `ns4-96r4` | The same note at Drive 0 and 3 |
| `ns4-xndm` | A long dry sample note to hold against a tuner |
| `ns4-hwe8` | A dry arpeggio that shows the gate against its step |
| `ns4-lla5`, `ns4-cdes` | A clock measurement or a board photo with readable crystals |
| `ns4-fcg1` | The 17 clips on the owner's computer |
| `ns4-pk7d` | A dry pluck with Drive on a known program |

`ns4-zyx9` and `ns4-strr` are archived.

## 6. Unchecked leads

From a search by the orchestrator session on 2026-12-27: captions only were read, no audio was heard and nothing was downloaded. **This note's author did not open any of them.** Times and contents are as reported.

| YouTube | Time | Reported content | Could serve |
|---|---|---|---|
| [NHSKScLaIco](https://www.youtube.com/watch?v=NHSKScLaIco) | 3:47 to 4:49; 3:04 to 3:22 | Pedal noise on and off, pedal hits with no notes; half damping | `ns4-pdnr` |
| [zxrACk9UaAo](https://www.youtube.com/watch?v=zxrACk9UaAo) | 6:00 to 6:53 | Saw with filter Drive off, 1, 2 | `ns4-96r4` (no Drive 3) |
| [mPWD8UNqJ5o](https://www.youtube.com/watch?v=mPWD8UNqJ5o) | 28:55 to 31:10; 7:49, 8:35, 9:18 | Likely a dry arpeggio; reverbs, layered | `ns4-hwe8`, `ns4-vkfv` |
| [8JOw8DusL10](https://www.youtube.com/watch?v=8JOw8DusL10) | 34:17 to 34:44 | B3 percussion on and off | organ |
| [ehYv0L3j82U](https://www.youtube.com/watch?v=ehYv0L3j82U) | 0:52 to 1:50 | Percussion level | organ |
| [Ghwf4ygPR4o](https://www.youtube.com/watch?v=Ghwf4ygPR4o) | 16:56 to 17:09 | Synth Unison off and on | `ns4-om1b`, `ns4-dxud` |
| [k2ptJvVI3T4](https://www.youtube.com/watch?v=k2ptJvVI3T4) | 2:22 to 3:09 | Samples one at a time | `ns4-xndm` |
| [Svl5F0igVZw](https://www.youtube.com/watch?v=Svl5F0igVZw) | 86 minutes | Factory library demo, may hold long notes | `ns4-zf7l` |
| [UU6j5o3YfaA](https://www.youtube.com/watch?v=UU6j5o3YfaA) | about 12:08 | Level, no input gain stated | `ns4-lvc1` |
| [ah-6_ENgfpc](https://www.youtube.com/watch?v=ah-6_ENgfpc) | not given | Reverbs on an Electro 6 (another model) | `ns4-vkfv` |

Forum posts on output level, links only, not opened: [t=14366](https://www.norduserforum.com/viewtopic.php?t=14366), [t=10552](https://www.norduserforum.com/viewtopic.php?t=10552), [p=181604](https://www.norduserforum.com/viewtopic.php?p=181604).

The same search reports nothing public for: absolute level, a piano note of 10 s, a Unison 0 to 3 ladder, Drive 3, every reverb tail alone, and the Vox attack.

## Implications

- Public files can be fetched again and checked against the CSV.
- Videos and forum files depend on the owner's copies. A note that uses one should record its size and SHA-256 when it is measured.

## Follow-ups

1. Analyse the recordings of the threads no note names (23729, 23867, 24266, 26030, 26120) and the organ presets of 26752.
2. The owner fills in the sources of section 4 and the Triple Pedal video link.
