//! The letter and the table were written with Word and Excel.

use memory::{Change, Line, compare};

fn read(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/files/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Lines as text, with the words that changed in brackets.
fn plain(lines: &[Line]) -> Vec<String> {
    let sign = |is| match is {
        "old" => "- ",
        "new" => "+ ",
        "skip" => "...",
        _ => "  ",
    };
    (lines.iter())
        .map(|line| {
            let parts = line.parts.iter().map(|part| match part.hit {
                true => format!("[{}]", part.text),
                false => part.text.clone(),
            });
            sign(line.is).to_owned() + &parts.collect::<String>()
        })
        .collect()
}

#[test]
fn says_which_words_of_a_letter_changed() {
    let change = compare(
        "Letter.docx",
        &read("letter-1.docx"),
        &read("letter-2.docx"),
    );
    let Change::Text {
        unit,
        changed,
        added,
        removed,
        lines,
    } = change
    else {
        panic!("{change:?}");
    };
    assert_eq!((unit, changed, added, removed), ("paragraph", 1, 1, 0));
    assert_eq!(
        plain(&lines),
        [
            "...",
            "  Dear Ms Khan,",
            "  my daughter was ill on Monday & Tuesday.",
            "- She will come back on [Thursday.]",
            "+ She will come back on [Friday.]",
            "  Thank you for your patience.",
            "  Amna",
            "+ P.S. Please send the homework.",
        ]
    );
}

#[test]
fn says_which_cells_of_a_table_changed() {
    let change = compare("costs.XLSX", &read("costs-1.xlsx"), &read("costs-2.xlsx"));
    let Change::Cells {
        changed,
        added,
        removed,
        cells,
    } = change
    else {
        panic!("{change:?}");
    };
    assert_eq!((changed, added, removed), (2, 1, 1));
    let all: Vec<_> = (cells.iter())
        .map(|one| {
            let text = |value: &Option<String>| value.clone().unwrap_or("-".into());
            format!(
                "{} {}: {} > {}",
                one.sheet,
                one.at,
                text(&one.old),
                text(&one.new)
            )
        })
        .collect();
    assert_eq!(
        all,
        [
            "Costs B3: 8500 > 9100",
            "Costs B4: 40500 > 41100",
            "Costs A5: - > Paid by Amna",
            "Costs A1: Item > -",
        ]
    );
}

fn text(old: &[u8], new: &[u8]) -> (usize, usize, usize) {
    match compare("notes.txt", old, new) {
        Change::Text {
            changed,
            added,
            removed,
            ..
        } => (changed, added, removed),
        other => panic!("{other:?}"),
    }
}

#[test]
fn reads_text_in_the_ways_that_windows_writes_it() {
    let wide = |text: &str| -> Vec<u8> {
        let units = text.encode_utf16().flat_map(u16::to_le_bytes);
        [0xff, 0xfe].into_iter().chain(units).collect()
    };
    assert_eq!(text(b"a\r\nb\r\n", b"a\r\nc\r\nd\r\n"), (1, 1, 0));
    assert_eq!(text(&wide("one\r\ntwo\r\n"), &wide("one\r\n")), (0, 0, 1));
    assert_eq!(
        text("سلام\nدنیا".as_bytes(), "سلام\nدوست".as_bytes()),
        (1, 0, 0)
    );
    assert_eq!(
        text(b"caf\xe9 au lait\nend\n", b"caf\xe9 noir\nend\n"),
        (1, 0, 0)
    );
}

#[test]
fn never_breaks_on_files_that_are_not_what_their_name_says() {
    let letter = read("letter-1.docx");
    assert_eq!(compare("a.docx", b"no", b"zip"), Change::Other);
    assert_eq!(compare("a.bin", &[0, 1], &[0, 2]), Change::Other);
    assert_eq!(compare("a.jpg", b"1", b"2"), Change::Picture);
    assert_eq!(compare("a", b"1", b"1"), Change::Same);
    // Cut off anywhere, or with one byte that is wrong.
    for at in (0..letter.len()).step_by(37) {
        compare("a.docx", &letter[..at], &letter);
        let mut hurt = letter.clone();
        hurt[at] ^= 0x55;
        compare("a.docx", &hurt, &letter);
        compare("a.xlsx", &hurt, &letter);
    }
}

#[test]
fn a_long_text_is_quick() {
    let old: String = (0..60_000).map(|i| format!("line {i}\n")).collect();
    let new: String = (0..60_000)
        .map(|i| format!("{} {}\n", i % 7, i * 31))
        .collect();
    let clock = std::time::Instant::now();
    compare("a.txt", old.as_bytes(), new.as_bytes());
    assert!(clock.elapsed().as_secs() < 5, "{:?}", clock.elapsed());
}
