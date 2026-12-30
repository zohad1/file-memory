# File Memory

[![CI](https://github.com/zohad1/file-memory/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/zohad1/file-memory/actions/workflows/ci.yml)

**Try it: [file-memory.vercel.app](https://file-memory.vercel.app)**

**Saved over it? The old one is still there.** A small Windows program that keeps a copy each time a file changes, says in words what changed, and brings any copy back with one click.

![A letter in Word: Thursday became Friday, and a line was added](docs/images/letter.webp)

- **Says what changed, not only when.** "1 paragraph changed, 1 added" for Word and PowerPoint, "2 cells changed" for Excel, lines for texts, and pictures side by side.
- **Never saves over something.** Before a copy goes back, the file that is there now is saved, so you can undo the undo.
- **Survives a power cut.** Each round of copies is one new file that is never changed again.
- **Notices ransomware.** If many files change at once, it warns you, keeps everything from before, and brings all files back.
- **Heals itself.** It reads its copies again to find a drive that goes bad. A second place, such as a USB stick, has the same copies and repairs the first one.
- **Is never silently off.** The top line always says when the last copy was made. If nothing can be saved, the window opens by itself.
- **Needs nothing.** One file of 2.7 MB, no installer, no account, and no internet.

![The website: a pretended computer that you can break, and the program beside it](docs/images/demo.webp)

## Get it

Download `file-memory.exe` from the [last release](https://github.com/zohad1/file-memory/releases/latest) and open it. Windows warns you the first time, because the program has no paid signature: choose "More info" and "Run anyway". `SHA256SUMS.txt` has the fingerprint of the file that GitHub built from this code.

If the program is gone one day, `restore.py` takes everything out of the memory. It needs Python and nothing else.

## Tested by breaking it

| Test | Times | Copies lost |
| --- | --- | --- |
| Power cut at a random step, on a pretended drive that loses, cuts or mixes up what it was not yet asked to keep | 12,000 | 0 |
| The real program killed on Windows, half of the times in the middle of writing a file | 60 | 0 |

The same power cuts with the simple order, one list that is written again each time, lost a finished copy in 87% of the cuts. If one of the two flushes is taken out of this program, its test fails at once. **No real plug has been pulled yet**, and it has not been used for months on somebody's own files. [How it works](docs/how-it-works.md) also says what it cannot do.

| On a laptop with an SSD | |
| --- | --- |
| First look at 9,111 files, 1.85 GB | 15 seconds, 1.1 GB in the memory |
| 8 bytes more in a file of 177 MB | 0.2 seconds, 222 kB more in the memory |
| While nothing changes | 18 MB of memory, 16 milliseconds of the processor in a minute |

## Build it

You need Rust, Node 22.18 or newer, and Windows for the program itself. The website and the tests of the engine also run on Linux.

```bash
npm install
npm run build:program    # target/release/file-memory.exe
npm run dev              # the website, on port 5173
```

| Command | What it does |
| --- | --- |
| `npm test` | Tests of the engine and of the program with real folders. `POWER_CUTS=4000` and `KILLS=60` make them longer |
| `npm run test:program` | The real window: Word files, deleted folders, the first start |
| `npm run test:e2e` | The website in Chrome, on a computer and a phone |
| `npm run build:demo` | The engine for the website. The result is in the repository, because the host has no Rust |

## Deploy the website

One project on Vercel in the free plan, with `vercel.json` as it is. It has only files, no server and no keys. The program itself comes from the release on GitHub, where `release.yml` builds it.

## More

- [How it works](docs/how-it-works.md) and what it cannot do
- [Architecture](docs/architecture.md)
- [Design](docs/design.md)
- Decisions: [the store](docs/adr/0001-one-new-file-for-each-round.md), [pieces](docs/adr/0002-cut-files-where-their-content-says-so.md), [noticing changes](docs/adr/0003-listen-and-look.md), [the window](docs/adr/0004-rust-and-the-webview-of-windows.md), [the alarm](docs/adr/0005-count-changes-instead-of-judging-them.md)

MIT License
